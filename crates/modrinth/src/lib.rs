use picocraft_core::{CoreError, ModLoaderKind, ensure_https};
use serde::{Deserialize, Serialize};
use url::Url;

/// Canonical Modrinth API v2 base endpoint.
pub const MODRINTH_API_V2_BASE: &str = "https://api.modrinth.com/v2";

/// Typed errors returned by the Modrinth integration crate.
#[derive(Debug, thiserror::Error)]
pub enum ModrinthError {
    /// Invalid search filter or pagination parameter.
    #[error("invalid Modrinth query: {0}")]
    InvalidQuery(String),

    /// Propagated core error (including HTTPS validation failures).
    #[error(transparent)]
    Core(#[from] CoreError),

    /// Placeholder error for Stage 6 capabilities in the Stage 1 stub.
    #[error("Modrinth capability not yet implemented: {0}")]
    NotImplemented(&'static str),
}

/// Lightweight mod summary card model for UI display.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModSummary {
    pub id: String,
    pub title: String,
    pub summary: String,
    pub loader: String,
}

/// Search parameters for querying Modrinth projects.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModSearchQuery {
    pub query: String,
    pub game_version: Option<String>,
    pub loader: Option<ModLoaderKind>,
    pub limit: u32,
    pub offset: u32,
}

impl ModSearchQuery {
    /// Validates pagination and query constraints before issuing an API call.
    pub fn validate(&self) -> Result<(), ModrinthError> {
        if self.limit == 0 || self.limit > 100 {
            return Err(ModrinthError::InvalidQuery(
                "limit must be within 1..=100".to_owned(),
            ));
        }
        Ok(())
    }
}

/// Modrinth client boundary consumed by the UI layer.
pub trait ModrinthClient: Send + Sync {
    /// Validates and returns the HTTPS Modrinth API base URL.
    fn api_base_url(&self) -> Result<Url, ModrinthError> {
        Ok(ensure_https(MODRINTH_API_V2_BASE)?)
    }

    /// Searches Modrinth mods matching `query`.
    fn search_mods(&self, query: &ModSearchQuery) -> Result<Vec<ModSummary>, ModrinthError>;
}

/// Stage 1 stub implementation of [`ModrinthClient`].
#[derive(Debug, Default, Clone, Copy)]
pub struct StubModrinthClient;

impl ModrinthClient for StubModrinthClient {
    fn search_mods(&self, query: &ModSearchQuery) -> Result<Vec<ModSummary>, ModrinthError> {
        query.validate()?;
        let _endpoint = self.api_base_url()?;
        Err(ModrinthError::NotImplemented(
            "Modrinth API search and SHA-512 install activate in Stage 6",
        ))
    }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]
mod tests {
    use super::*;

    #[test]
    fn stub_client_validates_https_endpoint_and_query_bounds() {
        let client = StubModrinthClient;
        let base = client.api_base_url().unwrap();
        assert_eq!(base.as_str(), MODRINTH_API_V2_BASE);

        let invalid_query = ModSearchQuery {
            query: "sodium".to_owned(),
            game_version: Some("1.21.4".to_owned()),
            loader: Some(ModLoaderKind::Fabric),
            limit: 0,
            offset: 0,
        };
        assert!(matches!(
            client.search_mods(&invalid_query),
            Err(ModrinthError::InvalidQuery(_))
        ));

        let valid_query = ModSearchQuery {
            query: "sodium".to_owned(),
            game_version: Some("1.21.4".to_owned()),
            loader: Some(ModLoaderKind::Fabric),
            limit: 20,
            offset: 0,
        };
        assert!(matches!(
            client.search_mods(&valid_query),
            Err(ModrinthError::NotImplemented(_))
        ));
    }
}
