use std::error::Error;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use picocraft_core::{
    CoreError, LauncherConfig, atomic_write, ensure_https, redact_secrets, sanitize_instance_slug,
};

static EDGE_SEQ: AtomicU64 = AtomicU64::new(0);

struct TempDirGuard {
    path: PathBuf,
}

impl TempDirGuard {
    fn new(prefix: &str) -> Result<Self, Box<dyn Error>> {
        let seq = EDGE_SEQ.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("{prefix}_{}_{}", std::process::id(), seq));
        fs::create_dir_all(&path)?;
        Ok(Self { path })
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

#[test]
fn ensure_https_edge_cases_and_utf8_safety() -> Result<(), Box<dyn Error>> {
    // Uppercase scheme should normalize to https
    let upper = ensure_https("  HTTPS://API.MODRINTH.COM/v2/search  ")?;
    assert_eq!(upper.scheme(), "https");
    assert_eq!(upper.host_str(), Some("api.modrinth.com"));

    // Userinfo in HTTPS URL
    let with_userinfo = ensure_https("https://user:pass@example.com/path")?;
    assert_eq!(with_userinfo.scheme(), "https");
    assert_eq!(with_userinfo.host_str(), Some("example.com"));
    assert_eq!(with_userinfo.username(), "user");
    assert_eq!(with_userinfo.password(), Some("pass"));

    // Rejected schemes & empty/whitespace
    assert!(matches!(
        ensure_https("http://example.com"),
        Err(CoreError::InsecureScheme(ref s)) if s == "http"
    ));
    assert!(matches!(
        ensure_https("HTTP://example.com"),
        Err(CoreError::InsecureScheme(ref s)) if s == "http"
    ));
    assert!(matches!(
        ensure_https("file:///etc/passwd"),
        Err(CoreError::InsecureScheme(ref s)) if s == "file"
    ));
    assert!(matches!(
        ensure_https("javascript:alert(1)"),
        Err(CoreError::InsecureScheme(ref s)) if s == "javascript"
    ));
    assert!(matches!(ensure_https(""), Err(CoreError::InvalidUrl(_))));
    assert!(matches!(
        ensure_https("   \t\r\n  "),
        Err(CoreError::InvalidUrl(_))
    ));
    assert!(matches!(
        ensure_https("HTTPS:///missing-host"),
        Err(CoreError::InvalidUrl(_))
    ));

    // Non-ASCII UTF-8 strings >= 9 bytes where byte 9 is mid-codepoint must NOT panic
    for non_ascii in [
        "ééééé",
        "một đường",
        "🦀🦀🦀",
        "https://vi.wikipedia.org/wiki/Việt_Nam",
    ] {
        let res = ensure_https(non_ascii);
        if non_ascii.starts_with("https://") {
            assert!(
                res.is_ok(),
                "expected valid IDN/UTF-8 https URL to succeed: {non_ascii}"
            );
        } else {
            assert!(
                matches!(res, Err(CoreError::InvalidUrl(_))),
                "expected InvalidUrl without panic for '{non_ascii}', got {res:?}"
            );
        }
    }

    Ok(())
}

#[test]
fn atomic_write_high_concurrency_stress_no_corruption_or_tmp_leftovers()
-> Result<(), Box<dyn Error>> {
    let guard = TempDirGuard::new("picocraft_atomic_stress")?;
    let target = guard.path.join("concurrent.json");

    std::thread::scope(|scope| {
        for thread_id in 0..8usize {
            let target_ref = &target;
            scope.spawn(move || {
                for iter in 0..25usize {
                    let payload = format!(
                        "{{\"thread\":{thread_id},\"iter\":{iter},\"pad\":\"{}\"}}",
                        "x".repeat(256)
                    );
                    if let Err(err) = atomic_write(target_ref, payload.as_bytes()) {
                        panic!("atomic_write failed on thread {thread_id} iter {iter}: {err}");
                    }
                }
            });
        }
    });

    let final_raw = fs::read_to_string(&target)?;
    let parsed: serde_json::Value = serde_json::from_str(&final_raw)?;
    assert!(parsed.get("thread").is_some());
    assert!(parsed.get("iter").is_some());

    let entries: Vec<String> = fs::read_dir(&guard.path)?
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(entries, vec!["concurrent.json".to_owned()]);

    Ok(())
}

#[test]
fn redact_secrets_handles_patterns_and_overlapping_secrets() {
    // Standard patterns
    let sample = concat!(
        "auth=bearer Tok3n.With-Chars_1+/=~; ",
        "xbl=xbl3.0 x=uhs999;xsts_val ",
        "--accessToken my_cli_tok ",
        "--accessToken=\"quoted secret value\" ",
        "{\"access_token\":\"at_1\",\"refresh_token\":\"rt_2\",\"id_token\":\"it_3\"} ",
        "jwt=eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiJ1c2VyIn0.sig_abc_123"
    );
    let out = redact_secrets(sample, &[]);
    assert!(!out.contains("Tok3n.With-Chars_1+/=~;"));
    assert!(!out.contains("uhs999;xsts_val"));
    assert!(!out.contains("my_cli_tok"));
    assert!(!out.contains("quoted secret value"));
    assert!(!out.contains("at_1"));
    assert!(!out.contains("rt_2"));
    assert!(!out.contains("it_3"));
    assert!(!out.contains("eyJhbGciOiJIUzI1NiJ9"));
    assert!(!out.contains("sig_abc_123"));

    // Overlapping explicit secrets (short substring + longer secret)
    let overlap = redact_secrets(
        "token=super_secret_value_xyz",
        &["secret", "super_secret_value_xyz"],
    );
    assert_eq!(overlap, "token=[REDACTED]");
}

#[test]
fn redact_secrets_masks_jwt_with_overlapping_explicit_secret() {
    // Explicit secret matching JWT prefix must NOT expose remaining JWT segments
    let jwt_overlap = redact_secrets(
        "jwt=eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjMifQ.signature_part",
        &["eyJhbGci"],
    );
    assert!(
        !jwt_overlap.contains("signature_part") && !jwt_overlap.contains("eyJzdWIiOiIxMjMifQ"),
        "JWT payload/signature leaked when explicit secret overlapped header: {jwt_overlap}"
    );
}

#[test]
fn redact_secrets_masks_jwt_followed_by_trailing_period() {
    // JWT followed immediately by sentence punctuation '.'
    let jwt_period = redact_secrets(
        "Failed with token eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjMifQ.sig_part_9.",
        &[],
    );
    assert!(
        !jwt_period.contains("eyJhbGciOiJIUzI1NiJ9") && !jwt_period.contains("sig_part_9"),
        "JWT followed by trailing period leaked: {jwt_period}"
    );
}

#[test]
fn sanitize_instance_slug_boundary_cases() -> Result<(), Box<dyn Error>> {
    // Valid slugs & trailing dots/spaces normalization
    assert_eq!(sanitize_instance_slug("my-inst.")?, "my-inst");
    assert_eq!(sanitize_instance_slug("  my-inst . ")?, "my-inst");
    assert_eq!(sanitize_instance_slug("Fabric 1.21.4")?, "fabric-1.21.4");
    assert_eq!(sanitize_instance_slug("mod_pack-01")?, "mod_pack-01");

    // 64-char max boundary
    let len_64 = "a".repeat(64);
    assert_eq!(sanitize_instance_slug(&len_64)?, len_64);
    let len_65 = "a".repeat(65);
    assert!(sanitize_instance_slug(&len_65).is_err());

    // Windows reserved names (bare, lowercase, with extensions, trailing dots)
    for reserved in [
        "CON",
        "con",
        "CON.txt",
        "con.tar.gz",
        "nul",
        "NUL.json",
        "com1",
        "COM9.log",
        "lpt1",
        "LPT9.dat",
        "PRN",
        "AUX.txt",
        "CON.",
    ] {
        assert!(
            sanitize_instance_slug(reserved).is_err(),
            "expected reserved name '{reserved}' to be rejected"
        );
    }

    // Traversal, separators, empty/relative
    for bad in [
        "",
        "   ",
        ".",
        "..",
        "...",
        ".-.",
        "a/b",
        "a\\b",
        "../up",
        "..\\up",
        "bad\0null",
        "bad:colon",
        "bad*star",
        "tiếng-việt",
    ] {
        assert!(
            sanitize_instance_slug(bad).is_err(),
            "expected unsafe slug '{bad}' to be rejected"
        );
    }

    Ok(())
}

#[test]
fn launcher_config_validate_exact_boundaries() {
    // min_mb = 255 -> Err; 256 -> Ok
    let mut cfg = LauncherConfig::default_g1gc();
    cfg.jvm_memory.min_mb = 255;
    assert!(matches!(
        cfg.validate(),
        Err(CoreError::ConfigValidation(_))
    ));

    cfg.jvm_memory.min_mb = 256;
    cfg.jvm_memory.max_mb = 256;
    assert!(cfg.validate().is_ok());

    // min_mb > max_mb -> Err
    cfg.jvm_memory.min_mb = 257;
    cfg.jvm_memory.max_mb = 256;
    assert!(matches!(
        cfg.validate(),
        Err(CoreError::ConfigValidation(_))
    ));

    // max_concurrent_downloads boundaries: 0 -> Err, 1 -> Ok, 8 -> Ok, 9 -> Err
    cfg = LauncherConfig::default_g1gc();
    cfg.max_concurrent_downloads = 0;
    assert!(matches!(
        cfg.validate(),
        Err(CoreError::ConfigValidation(_))
    ));

    cfg.max_concurrent_downloads = 1;
    assert!(cfg.validate().is_ok());

    cfg.max_concurrent_downloads = 8;
    assert!(cfg.validate().is_ok());

    cfg.max_concurrent_downloads = 9;
    assert!(matches!(
        cfg.validate(),
        Err(CoreError::ConfigValidation(_))
    ));

    // Whitespace-only azure_client_id: validate() permits optional field, has_azure_client_id() is false
    cfg = LauncherConfig::default_g1gc();
    cfg.azure_client_id = Some("   \t\n ".to_owned());
    assert!(cfg.validate().is_ok());
    assert!(!cfg.has_azure_client_id());

    // Empty/whitespace language -> Err
    cfg.language = "   ".to_owned();
    assert!(matches!(
        cfg.validate(),
        Err(CoreError::ConfigValidation(_))
    ));
}
