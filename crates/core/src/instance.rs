use std::fmt;

use serde::{Deserialize, Serialize};

use crate::error::CoreError;

/// Supported Minecraft mod loaders.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ModLoaderKind {
    Vanilla,
    Fabric,
    Quilt,
    Forge,
    NeoForge,
}

impl ModLoaderKind {
    /// Returns the lowercase identifier used in manifests and Modrinth queries.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Vanilla => "vanilla",
            Self::Fabric => "fabric",
            Self::Quilt => "quilt",
            Self::Forge => "forge",
            Self::NeoForge => "neoforge",
        }
    }
}

impl fmt::Display for ModLoaderKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Lightweight summary metadata for a configured Minecraft instance.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstanceSummary {
    pub id: String,
    pub name: String,
    pub minecraft_version: String,
    pub loader: ModLoaderKind,
    pub loader_version: Option<String>,
    pub java_major_version: Option<u32>,
    pub last_played_epoch_secs: Option<u64>,
}

const WINDOWS_RESERVED_NAMES: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// Validates and normalizes an instance folder slug for safe cross-platform storage.
///
/// Rejects empty values, `.` and `..`, path separators (`/` and `\`), control or Windows-illegal
/// filename characters, and Windows reserved device names (`CON`, `PRN`, `AUX`, `NUL`, `COM1`..`COM9`,
/// `LPT1`..`LPT9`, with or without an extension).
pub fn sanitize_instance_slug(name: &str) -> Result<String, CoreError> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err(CoreError::InvalidInstanceSlug(
            "instance slug must not be empty".to_owned(),
        ));
    }

    if trimmed == "." || trimmed == ".." {
        return Err(CoreError::InvalidInstanceSlug(format!(
            "'{trimmed}' is not a valid instance slug"
        )));
    }

    for ch in trimmed.chars() {
        if ch == '/'
            || ch == '\\'
            || ch == '\0'
            || ch.is_control()
            || matches!(ch, '<' | '>' | ':' | '"' | '|' | '?' | '*')
        {
            return Err(CoreError::InvalidInstanceSlug(
                "instance slug contains disallowed path or control characters".to_owned(),
            ));
        }
    }

    let mut slug = String::with_capacity(trimmed.len());
    let mut last_was_dash = false;

    for ch in trimmed.chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
            last_was_dash = false;
        } else if ch == '_' || ch == '.' {
            slug.push(ch);
            last_was_dash = false;
        } else if (ch == '-' || ch.is_whitespace()) && !last_was_dash {
            slug.push('-');
            last_was_dash = true;
        } else if !ch.is_whitespace() && ch != '-' {
            return Err(CoreError::InvalidInstanceSlug(format!(
                "unsupported character '{ch}' in instance slug"
            )));
        }
    }

    let cleaned = slug.trim_matches(|c| c == '-' || c == '.');
    if cleaned.is_empty() || cleaned == "." || cleaned == ".." {
        return Err(CoreError::InvalidInstanceSlug(
            "instance slug resolves to an empty or relative path".to_owned(),
        ));
    }

    if cleaned.len() > 64 {
        return Err(CoreError::InvalidInstanceSlug(
            "instance slug exceeds maximum length of 64 characters".to_owned(),
        ));
    }

    let stem = cleaned.split('.').next().unwrap_or(cleaned);
    let upper_stem = stem.to_ascii_uppercase();
    let upper_full = cleaned.to_ascii_uppercase();
    if WINDOWS_RESERVED_NAMES.contains(&upper_stem.as_str())
        || WINDOWS_RESERVED_NAMES.contains(&upper_full.as_str())
    {
        return Err(CoreError::InvalidInstanceSlug(format!(
            "'{cleaned}' is a reserved Windows device name"
        )));
    }

    Ok(cleaned.to_owned())
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]
mod tests {
    use super::*;

    #[test]
    fn sanitize_instance_slug_normalizes_valid_names() {
        assert_eq!(
            sanitize_instance_slug("Vanilla 1.21.4").unwrap(),
            "vanilla-1.21.4"
        );
        assert_eq!(
            sanitize_instance_slug("  Fabric_Opti  ").unwrap(),
            "fabric_opti"
        );
        assert_eq!(
            sanitize_instance_slug("neoforge-21").unwrap(),
            "neoforge-21"
        );
    }

    #[test]
    fn sanitize_instance_slug_rejects_unsafe_and_reserved_names() {
        for invalid in [
            "",
            "   ",
            ".",
            "..",
            "...",
            "foo/bar",
            "foo\\bar",
            "../escape",
            "CON",
            "con",
            "Con.txt",
            "NUL",
            "PRN",
            "AUX",
            "COM1",
            "com9.json",
            "LPT1",
            "lpt4",
            "bad:name",
            "bad*name",
        ] {
            assert!(
                sanitize_instance_slug(invalid).is_err(),
                "expected '{invalid}' to be rejected"
            );
        }
    }
}
