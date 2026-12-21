use serde::{Deserialize, Serialize};

use crate::error::CoreError;

const VI_LOCALE_JSON: &str = include_str!("../../../assets/locales/vi.json");

/// Navigation tab labels.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NavStrings {
    pub home: String,
    pub instances: String,
    pub mods: String,
    pub settings: String,
}

/// Home view strings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HomeStrings {
    pub page_title: String,
    pub hero_title: String,
    pub hero_subtitle: String,
    pub active_instance_label: String,
    pub no_active_instance: String,
    pub minecraft_version_label: String,
    pub loader_label: String,
    pub java_status_label: String,
    pub java_ready: String,
    pub java_auto_notice: String,
    pub account_status_label: String,
    pub account_verified: String,
    pub account_unverified_hint: String,
    pub launch_status_ready: String,
    pub launch_status_preparing: String,
}

/// Instances view strings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstanceStrings {
    pub page_title: String,
    pub page_subtitle: String,
    pub create_button: String,
    pub duplicate_button: String,
    pub delete_button: String,
    pub empty_title: String,
    pub empty_description: String,
    pub empty_cta: String,
    pub delete_confirm_title: String,
    pub delete_confirm_message: String,
    pub running_badge: String,
}

/// Mods view strings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModStrings {
    pub page_title: String,
    pub page_subtitle: String,
    pub search_placeholder: String,
    pub search_button: String,
    pub clear_filters: String,
    pub install_button: String,
    pub installed_badge: String,
    pub empty_title: String,
    pub empty_description: String,
    pub empty_cta: String,
    pub stage_notice: String,
}

/// Settings view strings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SettingsStrings {
    pub page_title: String,
    pub page_subtitle: String,
    pub language_label: String,
    pub azure_client_id_label: String,
    pub azure_client_id_placeholder: String,
    pub azure_client_id_hint: String,
    pub azure_client_id_missing: String,
    pub jvm_min_mb_label: String,
    pub jvm_max_mb_label: String,
    pub jvm_extra_args_label: String,
    pub instances_dir_label: String,
    pub instances_dir_default: String,
    pub max_concurrent_downloads_label: String,
    pub save_button: String,
    pub saved_message: String,
}

/// Shared loading, empty, and error state strings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StateStrings {
    pub loading_title: String,
    pub loading_message: String,
    pub empty_title: String,
    pub empty_message: String,
    pub empty_action: String,
    pub error_title: String,
    pub error_fix_label: String,
    pub error_config_message: String,
    pub error_config_fix: String,
    pub error_missing_azure_title: String,
    pub error_missing_azure_message: String,
    pub error_missing_azure_fix: String,
    pub retry_label: String,
}

/// Common reusable action and status strings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommonStrings {
    pub app_name: String,
    pub play: String,
    pub preparing: String,
    pub cancel: String,
    pub confirm_delete: String,
    pub save_changes: String,
    pub retry: String,
    pub ready: String,
    pub not_signed_in: String,
    pub sign_in_microsoft: String,
    pub create_instance: String,
    pub install_mod: String,
    pub clear_filters: String,
}

/// Legal and non-affiliation strings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LegalStrings {
    pub non_affiliation: String,
}

/// Complete typed localization bundle loaded from embedded JSON.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocaleStrings {
    pub nav: NavStrings,
    pub home: HomeStrings,
    pub instances: InstanceStrings,
    pub mods: ModStrings,
    pub settings: SettingsStrings,
    pub states: StateStrings,
    pub common: CommonStrings,
    pub legal: LegalStrings,
}

impl LocaleStrings {
    /// Parses the embedded Vietnamese translation bundle (`assets/locales/vi.json`)
    /// and verifies that no string field is empty.
    pub fn load_vietnamese() -> Result<Self, CoreError> {
        let bundle: Self = serde_json::from_str(VI_LOCALE_JSON)?;
        bundle.validate_non_empty()?;
        Ok(bundle)
    }

    fn validate_non_empty(&self) -> Result<(), CoreError> {
        let checks: &[(&str, &str)] = &[
            ("nav.home", &self.nav.home),
            ("nav.instances", &self.nav.instances),
            ("nav.mods", &self.nav.mods),
            ("nav.settings", &self.nav.settings),
            ("home.page_title", &self.home.page_title),
            ("home.hero_title", &self.home.hero_title),
            ("home.hero_subtitle", &self.home.hero_subtitle),
            (
                "home.active_instance_label",
                &self.home.active_instance_label,
            ),
            ("home.no_active_instance", &self.home.no_active_instance),
            (
                "home.minecraft_version_label",
                &self.home.minecraft_version_label,
            ),
            ("home.loader_label", &self.home.loader_label),
            ("home.java_status_label", &self.home.java_status_label),
            ("home.java_ready", &self.home.java_ready),
            ("home.java_auto_notice", &self.home.java_auto_notice),
            ("home.account_status_label", &self.home.account_status_label),
            ("home.account_verified", &self.home.account_verified),
            (
                "home.account_unverified_hint",
                &self.home.account_unverified_hint,
            ),
            ("home.launch_status_ready", &self.home.launch_status_ready),
            (
                "home.launch_status_preparing",
                &self.home.launch_status_preparing,
            ),
            ("instances.page_title", &self.instances.page_title),
            ("instances.page_subtitle", &self.instances.page_subtitle),
            ("instances.create_button", &self.instances.create_button),
            (
                "instances.duplicate_button",
                &self.instances.duplicate_button,
            ),
            ("instances.delete_button", &self.instances.delete_button),
            ("instances.empty_title", &self.instances.empty_title),
            (
                "instances.empty_description",
                &self.instances.empty_description,
            ),
            ("instances.empty_cta", &self.instances.empty_cta),
            (
                "instances.delete_confirm_title",
                &self.instances.delete_confirm_title,
            ),
            (
                "instances.delete_confirm_message",
                &self.instances.delete_confirm_message,
            ),
            ("instances.running_badge", &self.instances.running_badge),
            ("mods.page_title", &self.mods.page_title),
            ("mods.page_subtitle", &self.mods.page_subtitle),
            ("mods.search_placeholder", &self.mods.search_placeholder),
            ("mods.search_button", &self.mods.search_button),
            ("mods.clear_filters", &self.mods.clear_filters),
            ("mods.install_button", &self.mods.install_button),
            ("mods.installed_badge", &self.mods.installed_badge),
            ("mods.empty_title", &self.mods.empty_title),
            ("mods.empty_description", &self.mods.empty_description),
            ("mods.empty_cta", &self.mods.empty_cta),
            ("mods.stage_notice", &self.mods.stage_notice),
            ("settings.page_title", &self.settings.page_title),
            ("settings.page_subtitle", &self.settings.page_subtitle),
            ("settings.language_label", &self.settings.language_label),
            (
                "settings.azure_client_id_label",
                &self.settings.azure_client_id_label,
            ),
            (
                "settings.azure_client_id_placeholder",
                &self.settings.azure_client_id_placeholder,
            ),
            (
                "settings.azure_client_id_hint",
                &self.settings.azure_client_id_hint,
            ),
            (
                "settings.azure_client_id_missing",
                &self.settings.azure_client_id_missing,
            ),
            ("settings.jvm_min_mb_label", &self.settings.jvm_min_mb_label),
            ("settings.jvm_max_mb_label", &self.settings.jvm_max_mb_label),
            (
                "settings.jvm_extra_args_label",
                &self.settings.jvm_extra_args_label,
            ),
            (
                "settings.instances_dir_label",
                &self.settings.instances_dir_label,
            ),
            (
                "settings.instances_dir_default",
                &self.settings.instances_dir_default,
            ),
            (
                "settings.max_concurrent_downloads_label",
                &self.settings.max_concurrent_downloads_label,
            ),
            ("settings.save_button", &self.settings.save_button),
            ("settings.saved_message", &self.settings.saved_message),
            ("states.loading_title", &self.states.loading_title),
            ("states.loading_message", &self.states.loading_message),
            ("states.empty_title", &self.states.empty_title),
            ("states.empty_message", &self.states.empty_message),
            ("states.empty_action", &self.states.empty_action),
            ("states.error_title", &self.states.error_title),
            ("states.error_fix_label", &self.states.error_fix_label),
            (
                "states.error_config_message",
                &self.states.error_config_message,
            ),
            ("states.error_config_fix", &self.states.error_config_fix),
            (
                "states.error_missing_azure_title",
                &self.states.error_missing_azure_title,
            ),
            (
                "states.error_missing_azure_message",
                &self.states.error_missing_azure_message,
            ),
            (
                "states.error_missing_azure_fix",
                &self.states.error_missing_azure_fix,
            ),
            ("states.retry_label", &self.states.retry_label),
            ("common.app_name", &self.common.app_name),
            ("common.play", &self.common.play),
            ("common.preparing", &self.common.preparing),
            ("common.cancel", &self.common.cancel),
            ("common.confirm_delete", &self.common.confirm_delete),
            ("common.save_changes", &self.common.save_changes),
            ("common.retry", &self.common.retry),
            ("common.ready", &self.common.ready),
            ("common.not_signed_in", &self.common.not_signed_in),
            ("common.sign_in_microsoft", &self.common.sign_in_microsoft),
            ("common.create_instance", &self.common.create_instance),
            ("common.install_mod", &self.common.install_mod),
            ("common.clear_filters", &self.common.clear_filters),
            ("legal.non_affiliation", &self.legal.non_affiliation),
        ];

        for (key, value) in checks {
            if value.trim().is_empty() {
                return Err(CoreError::ConfigValidation(format!(
                    "localization key '{key}' must not be empty"
                )));
            }
        }

        Ok(())
    }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]
mod tests {
    use super::*;

    #[test]
    fn load_vietnamese_succeeds_with_non_empty_strings_and_legal_notice() {
        let locale = LocaleStrings::load_vietnamese().unwrap();
        assert_eq!(locale.nav.home, "Trang chủ");
        assert_eq!(locale.nav.instances, "Instance");
        assert_eq!(locale.nav.mods, "Mod");
        assert_eq!(locale.nav.settings, "Cài đặt");
        assert_eq!(locale.common.play, "Chơi");
        assert!(locale.legal.non_affiliation.contains("Mojang AB"));
        assert!(
            locale
                .legal
                .non_affiliation
                .contains("Microsoft Corporation")
        );
    }
}
