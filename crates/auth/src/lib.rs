use picocraft_core::{CoreError, LauncherConfig};
use serde::{Deserialize, Serialize};

/// Typed authentication and ownership verification errors.
///
/// Never includes OAuth, Xbox, XSTS, or Minecraft session tokens in error messages.
#[derive(Debug, thiserror::Error)]
pub enum AuthError {
    /// Azure Application (client) ID is missing or empty in launcher configuration.
    #[error("Azure Client ID is not configured")]
    MissingAzureClientId,

    /// No verified account is currently signed in.
    #[error("no signed-in Microsoft account")]
    NotSignedIn,

    /// Account has not completed online Minecraft ownership verification on this machine.
    #[error("Minecraft ownership has not been verified for this account")]
    EntitlementNotVerified,

    /// OS credential store is unavailable or locked.
    #[error("OS credential store unavailable: {0}")]
    KeyringUnavailable(String),

    /// Propagated core error.
    #[error(transparent)]
    Core(#[from] CoreError),

    /// Placeholder error for Stage 2 capabilities in the Stage 1 stub.
    #[error("authentication capability not yet implemented: {0}")]
    NotImplemented(&'static str),
}

/// Non-secret summary metadata for an authenticated Minecraft account.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountSummary {
    pub username: String,
    pub uuid: String,
    pub entitlement_verified: bool,
}

/// Authentication service boundary consumed by the UI layer.
pub trait AuthService: Send + Sync {
    /// Returns whether `config` contains a usable Azure Client ID.
    fn is_configured(&self, config: &LauncherConfig) -> bool {
        config.has_azure_client_id()
    }

    /// Returns the active verified account summary, if one exists.
    fn current_account(&self) -> Result<Option<AccountSummary>, AuthError>;

    /// Enforces verified-only offline eligibility; rejects unverified or bypass accounts.
    fn verify_offline_eligibility(&self, account: &AccountSummary) -> Result<(), AuthError> {
        if !account.entitlement_verified
            || account.username.trim().is_empty()
            || account.uuid.trim().is_empty()
        {
            return Err(AuthError::EntitlementNotVerified);
        }
        Ok(())
    }

    /// Initiates Microsoft OAuth2 sign-in after validating Azure Client ID configuration.
    fn start_device_code_sign_in(&self, config: &LauncherConfig) -> Result<(), AuthError>;

    /// Signs out and purges cached credentials for the active account.
    fn sign_out(&self) -> Result<(), AuthError>;
}

/// Stage 1 stub implementation of [`AuthService`] with zero network or keyring side effects.
#[derive(Debug, Default, Clone, Copy)]
pub struct StubAuthService;

impl AuthService for StubAuthService {
    fn current_account(&self) -> Result<Option<AccountSummary>, AuthError> {
        Ok(None)
    }

    fn start_device_code_sign_in(&self, config: &LauncherConfig) -> Result<(), AuthError> {
        if !self.is_configured(config) {
            return Err(AuthError::MissingAzureClientId);
        }
        Err(AuthError::NotImplemented(
            "Microsoft OAuth2 device-code flow activates in Stage 2",
        ))
    }

    fn sign_out(&self) -> Result<(), AuthError> {
        Err(AuthError::NotSignedIn)
    }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]
mod tests {
    use super::*;

    #[test]
    fn stub_auth_requires_azure_client_id_before_sign_in() {
        let service = StubAuthService;
        let mut cfg = LauncherConfig::default_g1gc();

        assert!(!service.is_configured(&cfg));
        assert!(matches!(
            service.start_device_code_sign_in(&cfg),
            Err(AuthError::MissingAzureClientId)
        ));

        cfg.azure_client_id = Some("00000000-0000-0000-0000-000000000000".to_owned());
        assert!(service.is_configured(&cfg));
        assert!(matches!(
            service.start_device_code_sign_in(&cfg),
            Err(AuthError::NotImplemented(_))
        ));
    }

    #[test]
    fn offline_eligibility_blocks_unverified_accounts() {
        let service = StubAuthService;

        let unverified = AccountSummary {
            username: "Steve".to_owned(),
            uuid: "00000000-0000-0000-0000-000000000001".to_owned(),
            entitlement_verified: false,
        };
        assert!(matches!(
            service.verify_offline_eligibility(&unverified),
            Err(AuthError::EntitlementNotVerified)
        ));

        let verified = AccountSummary {
            username: "Alex".to_owned(),
            uuid: "00000000-0000-0000-0000-000000000002".to_owned(),
            entitlement_verified: true,
        };
        assert!(service.verify_offline_eligibility(&verified).is_ok());
    }

    #[test]
    fn stub_auth_starts_signed_out() {
        let service = StubAuthService;
        assert_eq!(service.current_account().unwrap(), None);
        assert!(matches!(service.sign_out(), Err(AuthError::NotSignedIn)));
    }
}
