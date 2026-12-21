use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use url::Url;

use crate::error::CoreError;

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Validates that `raw` parses as an `https://` URL with a host.
///
/// Rejects `http://`, `file://`, `javascript:`, relative strings, and malformed URLs.
pub fn ensure_https(raw: &str) -> Result<Url, CoreError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(CoreError::InvalidUrl("URL is empty".to_owned()));
    }
    if trimmed
        .get(..9)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case("https:///"))
    {
        return Err(CoreError::InvalidUrl(
            "HTTPS URL must contain a non-empty host".to_owned(),
        ));
    }

    let parsed = Url::parse(trimmed).map_err(|err| CoreError::InvalidUrl(err.to_string()))?;
    if parsed.scheme() != "https" {
        return Err(CoreError::InsecureScheme(parsed.scheme().to_owned()));
    }

    if parsed.host_str().is_none() {
        return Err(CoreError::InvalidUrl(
            "HTTPS URL must contain a valid host".to_owned(),
        ));
    }

    Ok(parsed)
}

struct TempFileGuard {
    path: PathBuf,
    active: bool,
}

impl TempFileGuard {
    fn new(path: PathBuf) -> Self {
        Self { path, active: true }
    }

    fn disarm(&mut self) {
        self.active = false;
    }
}

impl Drop for TempFileGuard {
    fn drop(&mut self) {
        if self.active {
            let _ = fs::remove_file(&self.path);
        }
    }
}

/// Atomically writes `bytes` to `path` via a unique sibling temp file, `sync_all()`, and rename.
///
/// Parent directories are created automatically if missing. Any failure removes the temporary
/// staging file via an RAII guard so partial writes never corrupt the destination.
pub fn atomic_write(path: &Path, bytes: &[u8]) -> Result<(), CoreError> {
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| CoreError::Io {
            path: path.to_path_buf(),
            source: std::io::Error::new(
                ErrorKind::InvalidInput,
                "target path must include a valid UTF-8 file name",
            ),
        })?;

    let parent = match path.parent() {
        Some(dir) if !dir.as_os_str().is_empty() => {
            fs::create_dir_all(dir).map_err(|source| CoreError::Io {
                path: dir.to_path_buf(),
                source,
            })?;
            dir
        }
        _ => Path::new("."),
    };

    let pid = std::process::id();
    let mut attempts = 0u32;

    let (tmp_path, mut file) = loop {
        let seq = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let candidate = parent.join(format!("{file_name}.tmp.{pid}.{seq}"));
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(file) => break (candidate, file),
            Err(err) if err.kind() == ErrorKind::AlreadyExists && attempts < 16 => {
                attempts += 1;
            }
            Err(source) => {
                return Err(CoreError::Io {
                    path: candidate,
                    source,
                });
            }
        }
    };

    let mut guard = TempFileGuard::new(tmp_path.clone());

    file.write_all(bytes).map_err(|source| CoreError::Io {
        path: tmp_path.clone(),
        source,
    })?;
    file.flush().map_err(|source| CoreError::Io {
        path: tmp_path.clone(),
        source,
    })?;
    file.sync_all().map_err(|source| CoreError::Io {
        path: tmp_path.clone(),
        source,
    })?;
    drop(file);

    fs::rename(&tmp_path, path).map_err(|source| CoreError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    guard.disarm();
    tracing::debug!(path = %path.display(), bytes = bytes.len(), "atomically wrote file");

    Ok(())
}

/// Redacts explicit `secrets` and common authentication token patterns from `text`.
///
/// Covers explicit secret strings, `Bearer <token>`, `XBL3.0 x=<token>`, JWTs (`eyJ...`),
/// `--accessToken <val>` / `--accessToken=<val>`, and JSON token fields.
pub fn redact_secrets(text: &str, secrets: &[&str]) -> String {
    // Run structural pattern redactors first so partial explicit secrets cannot break pattern boundaries.
    let mut output = redact_bearer_tokens(text);
    output = redact_xbl_tokens(&output);
    output = redact_cli_access_token(&output);
    output = redact_json_token_fields(&output);
    output = redact_jwts(&output);

    // Replace longest explicit secrets first so shorter substrings do not leave fragments.
    let mut ordered: Vec<&str> = secrets.iter().copied().filter(|s| !s.is_empty()).collect();
    ordered.sort_by_key(|s| std::cmp::Reverse(s.len()));
    for secret in ordered {
        output = output.replace(secret, "[REDACTED]");
    }

    output
}

fn is_token_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'+' | b'/' | b'=' | b'~' | b';')
}

fn is_jwt_segment_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_')
}

fn redact_bearer_tokens(input: &str) -> String {
    let lower = input.to_ascii_lowercase();
    let needle = "bearer ";
    let mut out = String::with_capacity(input.len());
    let mut cursor = 0;

    while let Some(rel_idx) = lower[cursor..].find(needle) {
        let match_start = cursor + rel_idx;
        let token_start = match_start + needle.len();
        out.push_str(&input[cursor..token_start]);

        let bytes = input.as_bytes();
        let mut end = token_start;
        while end < bytes.len() && is_token_char(bytes[end]) {
            end += 1;
        }

        if end > token_start {
            out.push_str("[REDACTED]");
            cursor = end;
        } else {
            cursor = token_start;
        }
    }

    out.push_str(&input[cursor..]);
    out
}

fn redact_xbl_tokens(input: &str) -> String {
    let lower = input.to_ascii_lowercase();
    let needle = "xbl3.0 x=";
    let mut out = String::with_capacity(input.len());
    let mut cursor = 0;

    while let Some(rel_idx) = lower[cursor..].find(needle) {
        let match_start = cursor + rel_idx;
        let token_start = match_start + needle.len();
        out.push_str(&input[cursor..token_start]);

        let bytes = input.as_bytes();
        let mut end = token_start;
        while end < bytes.len() && is_token_char(bytes[end]) {
            end += 1;
        }

        if end > token_start {
            out.push_str("[REDACTED]");
            cursor = end;
        } else {
            cursor = token_start;
        }
    }

    out.push_str(&input[cursor..]);
    out
}

fn redact_cli_access_token(input: &str) -> String {
    let needle = "--accessToken";
    let mut out = String::with_capacity(input.len());
    let mut cursor = 0;

    while let Some(rel_idx) = input[cursor..].find(needle) {
        let match_start = cursor + rel_idx;
        let after_flag = match_start + needle.len();
        let bytes = input.as_bytes();

        if after_flag < bytes.len() && (bytes[after_flag] == b'=' || bytes[after_flag] == b' ') {
            let sep_end = after_flag + 1;
            let mut val_start = sep_end;
            if bytes[after_flag] == b' ' {
                while val_start < bytes.len() && bytes[val_start] == b' ' {
                    val_start += 1;
                }
            }

            out.push_str(&input[cursor..val_start]);

            if val_start < bytes.len() && bytes[val_start] == b'"' {
                let mut end = val_start + 1;
                while end < bytes.len() && bytes[end] != b'"' {
                    end += 1;
                }
                if end < bytes.len() {
                    end += 1;
                }
                out.push_str("\"[REDACTED]\"");
                cursor = end;
            } else {
                let mut end = val_start;
                while end < bytes.len() && !bytes[end].is_ascii_whitespace() {
                    end += 1;
                }
                if end > val_start {
                    out.push_str("[REDACTED]");
                    cursor = end;
                } else {
                    cursor = val_start;
                }
            }
        } else {
            out.push_str(&input[cursor..after_flag]);
            cursor = after_flag;
        }
    }

    out.push_str(&input[cursor..]);
    out
}

fn redact_json_token_fields(input: &str) -> String {
    const KEYS: &[&str] = &[
        "\"access_token\"",
        "\"refresh_token\"",
        "\"id_token\"",
        "\"xsts_token\"",
        "\"client_secret\"",
        "\"accessToken\"",
    ];

    let mut current = input.to_owned();
    for key in KEYS {
        current = redact_single_json_key(&current, key);
    }
    current
}

fn redact_single_json_key(input: &str, key: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut cursor = 0;

    while let Some(rel_idx) = input[cursor..].find(key) {
        let key_end = cursor + rel_idx + key.len();
        let bytes = input.as_bytes();
        let mut idx = key_end;

        while idx < bytes.len() && bytes[idx].is_ascii_whitespace() {
            idx += 1;
        }
        if idx >= bytes.len() || bytes[idx] != b':' {
            out.push_str(&input[cursor..key_end]);
            cursor = key_end;
            continue;
        }
        idx += 1;
        while idx < bytes.len() && bytes[idx].is_ascii_whitespace() {
            idx += 1;
        }
        if idx >= bytes.len() || bytes[idx] != b'"' {
            out.push_str(&input[cursor..idx]);
            cursor = idx;
            continue;
        }

        let val_start = idx + 1;
        let mut val_end = val_start;
        while val_end < bytes.len() {
            if bytes[val_end] == b'\\' && val_end + 1 < bytes.len() {
                val_end += 2;
                continue;
            }
            if bytes[val_end] == b'"' {
                break;
            }
            val_end += 1;
        }

        if val_end < bytes.len() {
            out.push_str(&input[cursor..val_start]);
            out.push_str("[REDACTED]");
            cursor = val_end;
        } else {
            out.push_str(&input[cursor..key_end]);
            cursor = key_end;
        }
    }

    out.push_str(&input[cursor..]);
    out
}

fn redact_jwts(input: &str) -> String {
    let needle = "eyJ";
    let mut out = String::with_capacity(input.len());
    let mut cursor = 0;

    while let Some(rel_idx) = input[cursor..].find(needle) {
        let start = cursor + rel_idx;
        // Require a non-JWT-character boundary before "eyJ" so we don't match mid-word.
        if start > 0 && is_jwt_segment_char(input.as_bytes()[start - 1]) {
            out.push_str(&input[cursor..start + needle.len()]);
            cursor = start + needle.len();
            continue;
        }

        if let Some(jwt_end) = scan_jwt_end(input.as_bytes(), start) {
            out.push_str(&input[cursor..start]);
            out.push_str("[REDACTED_JWT]");
            cursor = jwt_end;
        } else {
            out.push_str(&input[cursor..start + needle.len()]);
            cursor = start + needle.len();
        }
    }

    out.push_str(&input[cursor..]);
    out
}

fn scan_jwt_end(bytes: &[u8], start: usize) -> Option<usize> {
    let mut i = start;
    while i < bytes.len() && is_jwt_segment_char(bytes[i]) {
        i += 1;
    }
    if i == start || i >= bytes.len() || bytes[i] != b'.' {
        return None;
    }
    i += 1;

    let seg2_start = i;
    while i < bytes.len() && is_jwt_segment_char(bytes[i]) {
        i += 1;
    }
    if i == seg2_start || i >= bytes.len() || bytes[i] != b'.' {
        return None;
    }
    i += 1;

    let seg3_start = i;
    while i < bytes.len() && is_jwt_segment_char(bytes[i]) {
        i += 1;
    }
    if i == seg3_start {
        return None;
    }

    // Do not match if a 4th dot-separated JWT segment immediately follows,
    // while still allowing trailing sentence punctuation such as '.'.
    if i + 1 < bytes.len() && bytes[i] == b'.' && is_jwt_segment_char(bytes[i + 1]) {
        return None;
    }

    Some(i)
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]
mod tests {
    use super::*;

    #[test]
    fn ensure_https_accepts_valid_https_urls() {
        let parsed = ensure_https("https://api.modrinth.com/v2/search?query=sodium").unwrap();
        assert_eq!(parsed.scheme(), "https");
        assert_eq!(parsed.host_str(), Some("api.modrinth.com"));
    }

    #[test]
    fn ensure_https_rejects_non_https_and_malformed_urls() {
        assert!(matches!(
            ensure_https("http://example.com/file.jar"),
            Err(CoreError::InsecureScheme(s)) if s == "http"
        ));
        assert!(matches!(
            ensure_https("file:///etc/passwd"),
            Err(CoreError::InsecureScheme(s)) if s == "file"
        ));
        assert!(matches!(
            ensure_https("javascript:alert(1)"),
            Err(CoreError::InsecureScheme(s)) if s == "javascript"
        ));
        assert!(matches!(ensure_https(""), Err(CoreError::InvalidUrl(_))));
        assert!(matches!(
            ensure_https("not a url"),
            Err(CoreError::InvalidUrl(_))
        ));
        assert!(matches!(
            ensure_https("https:///missing-host"),
            Err(CoreError::InvalidUrl(_))
        ));
        assert!(matches!(
            ensure_https("https://"),
            Err(CoreError::InvalidUrl(_))
        ));
        assert!(matches!(
            ensure_https("ééééé"),
            Err(CoreError::InvalidUrl(_))
        ));
    }

    #[test]
    fn atomic_write_handles_concurrent_writers_cleanly() {
        let temp_root = std::env::temp_dir().join(format!(
            "picocraft_concurrent_atomic_{}_{}",
            std::process::id(),
            TEMP_COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        let target = temp_root.join("shared.json");

        std::thread::scope(|scope| {
            for idx in 0..8u32 {
                let target_ref = &target;
                scope.spawn(move || {
                    let payload = format!("{{\"writer\":{idx}}}");
                    atomic_write(target_ref, payload.as_bytes()).unwrap();
                });
            }
        });

        let final_contents = fs::read_to_string(&target).unwrap();
        assert!(final_contents.starts_with("{\"writer\":"));
        assert!(final_contents.ends_with('}'));

        let entries: Vec<_> = fs::read_dir(&temp_root)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(entries, vec!["shared.json".to_owned()]);

        let _ = fs::remove_dir_all(&temp_root);
    }

    #[test]
    fn atomic_write_creates_parents_writes_content_and_leaves_no_tmp_files() {
        let temp_root = std::env::temp_dir().join(format!(
            "picocraft_atomic_test_{}_{}",
            std::process::id(),
            TEMP_COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        let target = temp_root.join("nested").join("dir").join("config.toml");

        atomic_write(&target, b"first = 1\n").unwrap();
        assert_eq!(fs::read_to_string(&target).unwrap(), "first = 1\n");

        atomic_write(&target, b"second = 2\n").unwrap();
        assert_eq!(fs::read_to_string(&target).unwrap(), "second = 2\n");

        let entries: Vec<_> = fs::read_dir(target.parent().unwrap())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(entries, vec!["config.toml".to_owned()]);

        let _ = fs::remove_dir_all(&temp_root);
    }

    #[test]
    fn redact_secrets_masks_explicit_and_pattern_tokens() {
        let raw = concat!(
            "Authorization: Bearer abc123.def-456_ghi ",
            "XBL3.0 x=uhs123;xsts_secret_value ",
            "jwt=eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjMifQ.sig_value_99 ",
            "--accessToken mc_session_secret_42 ",
            "--accessToken=mc_eq_secret ",
            "{\"access_token\":\"at_json_val\",\"refresh_token\": \"rt_json_val\"} ",
            "custom=my-explicit-secret"
        );

        let redacted = redact_secrets(raw, &["my-explicit-secret"]);

        assert!(!redacted.contains("abc123.def-456_ghi"));
        assert!(!redacted.contains("uhs123;xsts_secret_value"));
        assert!(!redacted.contains("eyJhbGciOiJIUzI1NiJ9"));
        assert!(!redacted.contains("mc_session_secret_42"));
        assert!(!redacted.contains("mc_eq_secret"));
        assert!(!redacted.contains("at_json_val"));
        assert!(!redacted.contains("rt_json_val"));
        assert!(!redacted.contains("my-explicit-secret"));
        assert!(redacted.contains("Bearer [REDACTED]"));
        assert!(redacted.contains("XBL3.0 x=[REDACTED]"));
        assert!(redacted.contains("[REDACTED_JWT]"));
        assert!(redacted.contains("--accessToken [REDACTED]"));
        assert!(redacted.contains("--accessToken=[REDACTED]"));
        assert!(redacted.contains("\"access_token\":\"[REDACTED]\""));
        assert!(redacted.contains("\"refresh_token\": \"[REDACTED]\""));

        let jwt_with_overlap_and_period = redact_secrets(
            "Token eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjMifQ.sig_99.",
            &["eyJhbGci"],
        );
        assert_eq!(jwt_with_overlap_and_period, "Token [REDACTED_JWT].");
    }
}
