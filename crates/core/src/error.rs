use std::path::PathBuf;

/// Typed errors returned by `picocraft_core`.
///
/// Display messages are intentionally free of authentication tokens or secrets.
#[derive(Debug, thiserror::Error)]
pub enum CoreError {
    /// Filesystem I/O failure bound to a specific path.
    #[error("I/O error at '{path}': {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    /// Configuration validation failure.
    #[error("invalid configuration: {0}")]
    ConfigValidation(String),

    /// TOML deserialization failure.
    #[error("failed to parse TOML configuration: {0}")]
    TomlParse(#[from] toml::de::Error),

    /// TOML serialization failure.
    #[error("failed to serialize TOML configuration: {0}")]
    TomlSerialize(#[from] toml::ser::Error),

    /// JSON parsing or serialization failure.
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),

    /// Malformed or unusable URL.
    #[error("invalid URL: {0}")]
    InvalidUrl(String),

    /// Non-HTTPS URL scheme rejected by security policy.
    #[error("insecure URL scheme '{0}' rejected; only https:// is permitted")]
    InsecureScheme(String),

    /// Required OS directory could not be resolved.
    #[error("could not resolve OS directory: {0}")]
    UnavailableDirectory(&'static str),

    /// Instance folder slug failed safety or platform filename validation.
    #[error("invalid instance slug: {0}")]
    InvalidInstanceSlug(String),
}
