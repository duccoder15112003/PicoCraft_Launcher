use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use picocraft_auth::{AccountSummary, AuthError, AuthService, StubAuthService};
use picocraft_core::{
    CoreError, InstanceSummary, LauncherConfig, LauncherPaths, LocaleStrings, ModLoaderKind,
};
use picocraft_modrinth::{
    ModSearchQuery, ModSummary, ModrinthClient, ModrinthError, StubModrinthClient,
};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

use crate::slint_generated::{AppWindow, I18n, InstanceCardItem, ModCardItem};

/// Operational state for every data-driven view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewStatus {
    Ready,
    #[allow(dead_code)] // Activated by Stage 2+ async operations and tested in Stage 1 unit tests
    Loading,
    Empty,
    Error,
}

impl ViewStatus {
    /// Returns the string token bound to Slint view components.
    pub fn as_slint_str(self) -> &'static str {
        match self {
            Self::Ready => "ready",
            Self::Loading => "loading",
            Self::Empty => "empty",
            Self::Error => "error",
        }
    }
}

/// Localized, actionable error banner model surfaced to Slint views.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UiErrorBanner {
    pub title: String,
    pub message: String,
    pub fix_hint: String,
    pub retryable: bool,
}

impl UiErrorBanner {
    /// Maps a core domain error into a Vietnamese user-facing error banner.
    pub fn from_core_error(err: &CoreError, locale: &LocaleStrings) -> Self {
        match err {
            CoreError::ConfigValidation(detail) => Self {
                title: locale.states.error_title.clone(),
                message: format!("{} ({detail})", locale.states.error_config_message),
                fix_hint: locale.states.error_config_fix.clone(),
                retryable: true,
            },
            CoreError::TomlParse(_) => Self {
                title: locale.states.error_title.clone(),
                message: locale.states.error_config_message.clone(),
                fix_hint: locale.states.error_config_fix.clone(),
                retryable: true,
            },
            other => Self {
                title: locale.states.error_title.clone(),
                message: other.to_string(),
                fix_hint: locale.states.error_config_fix.clone(),
                retryable: true,
            },
        }
    }

    /// Maps an authentication service error into a localized banner.
    pub fn from_auth_error(err: &AuthError, locale: &LocaleStrings) -> Self {
        match err {
            AuthError::MissingAzureClientId => Self {
                title: locale.states.error_missing_azure_title.clone(),
                message: locale.states.error_missing_azure_message.clone(),
                fix_hint: locale.states.error_missing_azure_fix.clone(),
                retryable: true,
            },
            AuthError::Core(core_err) => Self::from_core_error(core_err, locale),
            other => Self {
                title: locale.states.error_title.clone(),
                message: other.to_string(),
                fix_hint: locale.home.account_unverified_hint.clone(),
                retryable: true,
            },
        }
    }

    /// Maps a Modrinth client error into a localized banner.
    pub fn from_modrinth_error(err: &ModrinthError, locale: &LocaleStrings) -> Self {
        match err {
            ModrinthError::NotImplemented(_) => Self {
                title: locale.mods.page_title.clone(),
                message: locale.mods.stage_notice.clone(),
                fix_hint: locale.mods.empty_description.clone(),
                retryable: true,
            },
            ModrinthError::Core(core_err) => Self::from_core_error(core_err, locale),
            other => Self {
                title: locale.states.error_title.clone(),
                message: other.to_string(),
                fix_hint: locale.mods.empty_description.clone(),
                retryable: true,
            },
        }
    }
}

/// Raw string inputs captured from the Settings view form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingsFormInput {
    pub language: String,
    pub azure_client_id: String,
    pub jvm_min_mb: String,
    pub jvm_max_mb: String,
    pub instances_dir: String,
    pub max_concurrent_downloads: String,
}

impl SettingsFormInput {
    /// Builds a form draft initialized from a persisted [`LauncherConfig`].
    pub fn from_config(config: &LauncherConfig) -> Self {
        Self {
            language: config.language.clone(),
            azure_client_id: config.azure_client_id.clone().unwrap_or_default(),
            jvm_min_mb: config.jvm_memory.min_mb.to_string(),
            jvm_max_mb: config.jvm_memory.max_mb.to_string(),
            instances_dir: config
                .instances_dir
                .as_ref()
                .map(|p| p.display().to_string())
                .unwrap_or_default(),
            max_concurrent_downloads: config.max_concurrent_downloads.to_string(),
        }
    }

    /// Parses and validates the settings form into a [`LauncherConfig`].
    pub fn to_validated_config(
        &self,
        base_config: &LauncherConfig,
        locale: &LocaleStrings,
    ) -> Result<LauncherConfig, UiErrorBanner> {
        let min_mb = self
            .jvm_min_mb
            .trim()
            .parse::<u32>()
            .map_err(|_| UiErrorBanner {
                title: locale.states.error_title.clone(),
                message: locale.states.error_config_message.clone(),
                fix_hint: locale.states.error_config_fix.clone(),
                retryable: true,
            })?;

        let max_mb = self
            .jvm_max_mb
            .trim()
            .parse::<u32>()
            .map_err(|_| UiErrorBanner {
                title: locale.states.error_title.clone(),
                message: locale.states.error_config_message.clone(),
                fix_hint: locale.states.error_config_fix.clone(),
                retryable: true,
            })?;

        let max_concurrent_downloads = self
            .max_concurrent_downloads
            .trim()
            .parse::<usize>()
            .map_err(|_| UiErrorBanner {
                title: locale.states.error_title.clone(),
                message: locale.states.error_config_message.clone(),
                fix_hint: locale.states.error_config_fix.clone(),
                retryable: true,
            })?;

        let mut next = base_config.clone();
        next.language = self.language.trim().to_owned();
        next.azure_client_id = trimmed_opt(&self.azure_client_id);
        next.instances_dir = trimmed_opt(&self.instances_dir).map(PathBuf::from);
        next.jvm_memory.min_mb = min_mb;
        next.jvm_memory.max_mb = max_mb;
        next.max_concurrent_downloads = max_concurrent_downloads;

        next.validate()
            .map_err(|err| UiErrorBanner::from_core_error(&err, locale))?;

        Ok(next)
    }
}

fn trimmed_opt(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_owned())
    }
}

/// Pure presentation state driving all four tabs of `AppWindow`.
#[derive(Debug, Clone)]
pub struct AppState {
    pub locale: LocaleStrings,
    pub paths: LauncherPaths,
    pub config: LauncherConfig,
    pub active_tab: i32,
    pub home_status: ViewStatus,
    pub instances_status: ViewStatus,
    pub mods_status: ViewStatus,
    pub settings_status: ViewStatus,
    pub home_error: Option<UiErrorBanner>,
    pub instances_error: Option<UiErrorBanner>,
    pub mods_error: Option<UiErrorBanner>,
    pub settings_error: Option<UiErrorBanner>,
    pub settings_saved: bool,
    pub settings_draft: SettingsFormInput,
    pub home_preparing: bool,
    pub home_launch_note: String,
    pub instances_notice: String,
    pub instances: Vec<InstanceSummary>,
    pub selected_instance_id: Option<String>,
    pub pending_delete_instance: Option<(String, String)>,
    pub mods: Vec<ModSummary>,
    pub account: Option<AccountSummary>,
}

impl AppState {
    /// Initializes Stage 1 presentation state from resolved paths, config, and locale.
    pub fn new(
        locale: LocaleStrings,
        paths: LauncherPaths,
        config: LauncherConfig,
        startup_config_error: Option<CoreError>,
    ) -> Self {
        let auth = StubAuthService;
        let account = auth.current_account().ok().flatten();

        let default_instance = InstanceSummary {
            id: "vanilla-1.21.4".to_owned(),
            name: "Vanilla 1.21.4".to_owned(),
            minecraft_version: "1.21.4".to_owned(),
            loader: ModLoaderKind::Vanilla,
            loader_version: None,
            java_major_version: Some(21),
            last_played_epoch_secs: None,
        };

        let settings_error = startup_config_error
            .as_ref()
            .map(|err| UiErrorBanner::from_core_error(err, &locale));
        let settings_draft = SettingsFormInput::from_config(&config);
        let home_launch_note = locale.home.java_auto_notice.clone();

        Self {
            locale,
            paths,
            config,
            active_tab: 0,
            home_status: ViewStatus::Ready,
            instances_status: ViewStatus::Ready,
            mods_status: ViewStatus::Empty,
            settings_status: ViewStatus::Ready,
            home_error: None,
            instances_error: None,
            mods_error: None,
            settings_error,
            settings_saved: false,
            settings_draft,
            home_preparing: false,
            home_launch_note,
            instances_notice: String::new(),
            instances: vec![default_instance],
            selected_instance_id: Some("vanilla-1.21.4".to_owned()),
            pending_delete_instance: None,
            mods: Vec::new(),
            account,
        }
    }

    /// Returns the currently selected instance summary, if any.
    pub fn active_instance(&self) -> Option<&InstanceSummary> {
        let id = self.selected_instance_id.as_deref()?;
        self.instances.iter().find(|item| item.id == id)
    }

    /// Sets the active navigation tab within bounds `0..=3`.
    pub fn set_active_tab(&mut self, index: i32) {
        if (0..=3).contains(&index) {
            self.active_tab = index;
        }
    }

    /// Selects an existing instance by ID and updates Home/Instance readiness.
    pub fn select_instance(&mut self, id: &str) {
        if self.instances.iter().any(|item| item.id == id) {
            self.selected_instance_id = Some(id.to_owned());
            self.home_status = ViewStatus::Ready;
            self.home_error = None;
        }
    }

    /// Marks the given tab (`0..=3`) as loading while an operation is in flight.
    #[allow(dead_code)] // Activated by Stage 2+ async tasks and tested in Stage 1 unit tests
    pub fn begin_loading(&mut self, tab: i32) {
        match tab {
            0 => {
                self.home_error = None;
                self.home_status = ViewStatus::Loading;
            }
            1 => {
                self.instances_error = None;
                self.instances_status = ViewStatus::Loading;
            }
            2 => {
                self.mods_error = None;
                self.mods_status = ViewStatus::Loading;
            }
            3 => {
                self.settings_error = None;
                self.settings_status = ViewStatus::Loading;
            }
            _ => {}
        }
    }

    /// Handles clicking the `Chơi` button in Stage 1 (gates on verified account & config).
    pub fn trigger_play(&mut self, auth: &dyn AuthService) {
        self.home_error = None;
        if let Err(err) = auth.start_device_code_sign_in(&self.config) {
            let banner = UiErrorBanner::from_auth_error(&err, &self.locale);
            self.home_launch_note = banner.message.clone();
            self.home_error = Some(banner);
            self.home_status = ViewStatus::Error;
        }
    }

    /// Recovers Home back to `Ready` (or `Empty` if no instances exist).
    pub fn retry_home(&mut self) {
        self.home_error = None;
        self.home_launch_note = self.locale.home.java_auto_notice.clone();
        self.home_status = if self.instances.is_empty() {
            ViewStatus::Empty
        } else {
            ViewStatus::Ready
        };
    }

    /// Opens the delete confirmation modal for an instance.
    pub fn request_delete_instance(&mut self, id: &str, name: &str) {
        self.pending_delete_instance = Some((id.to_owned(), name.to_owned()));
    }

    /// Cancels any pending destructive delete action.
    pub fn cancel_delete_instance(&mut self) {
        self.pending_delete_instance = None;
    }

    /// Confirms deletion of the pending instance and updates empty/ready states.
    pub fn confirm_delete_instance(&mut self) {
        let Some((target_id, _)) = self.pending_delete_instance.take() else {
            return;
        };

        self.instances.retain(|item| item.id != target_id);
        if self.selected_instance_id.as_deref() == Some(target_id.as_str()) {
            self.selected_instance_id = self.instances.first().map(|item| item.id.clone());
        }

        if self.instances.is_empty() {
            self.instances_status = ViewStatus::Empty;
            self.home_status = ViewStatus::Empty;
        } else {
            self.instances_status = ViewStatus::Ready;
            self.home_status = ViewStatus::Ready;
        }
    }

    /// Creates a Stage-1 placeholder instance when requested from Empty state or `+ Tạo instance`.
    pub fn create_stage1_instance(&mut self) {
        let next_num = self.instances.len() + 1;
        let id = if self.instances.is_empty() {
            "vanilla-1.21.4".to_owned()
        } else {
            format!("vanilla-1.21.4-{next_num}")
        };
        let name = if self.instances.is_empty() {
            "Vanilla 1.21.4".to_owned()
        } else {
            format!("Vanilla 1.21.4 #{next_num}")
        };

        let item = InstanceSummary {
            id: id.clone(),
            name,
            minecraft_version: "1.21.4".to_owned(),
            loader: ModLoaderKind::Vanilla,
            loader_version: None,
            java_major_version: Some(21),
            last_played_epoch_secs: None,
        };
        self.instances.push(item);
        self.selected_instance_id = Some(id);
        self.instances_status = ViewStatus::Ready;
        self.home_status = ViewStatus::Ready;
        self.instances_notice.clear();
    }

    /// Duplicates an existing instance card in Stage 1 presentation state.
    pub fn duplicate_instance(&mut self, source_id: &str) {
        let Some(source) = self
            .instances
            .iter()
            .find(|item| item.id == source_id)
            .cloned()
        else {
            return;
        };
        let copy_id = format!("{}-copy-{}", source.id, self.instances.len() + 1);
        let copy_name = format!(
            "{} ({})",
            source.name, self.locale.instances.duplicate_button
        );
        self.instances.push(InstanceSummary {
            id: copy_id,
            name: copy_name,
            ..source
        });
        self.instances_status = ViewStatus::Ready;
    }

    /// Runs a Stage-1 Modrinth search stub check, mapping errors cleanly to UI state.
    pub fn search_mods(&mut self, raw_query: &str, client: &dyn ModrinthClient) {
        let query = ModSearchQuery {
            query: raw_query.trim().to_owned(),
            game_version: self.active_instance().map(|i| i.minecraft_version.clone()),
            loader: self.active_instance().map(|i| i.loader),
            limit: 20,
            offset: 0,
        };
        match client.search_mods(&query) {
            Ok(results) => {
                self.mods_error = None;
                self.mods_status = if results.is_empty() {
                    ViewStatus::Empty
                } else {
                    ViewStatus::Ready
                };
                self.mods = results;
            }
            Err(err) => {
                self.mods_error = Some(UiErrorBanner::from_modrinth_error(&err, &self.locale));
                self.mods_status = ViewStatus::Error;
            }
        }
    }

    /// Clears mod filters and resets the Mods view to its clean empty state.
    pub fn clear_mod_filters(&mut self) {
        self.mods.clear();
        self.mods_error = None;
        self.mods_status = ViewStatus::Empty;
    }

    /// Validates and atomically persists updated settings to `config.toml`.
    ///
    /// Preserves `self.settings_draft` when validation or I/O fails so unsaved edits are not lost.
    pub fn save_settings(&mut self, form: &SettingsFormInput) -> bool {
        self.settings_saved = false;
        self.settings_draft = form.clone();
        match form.to_validated_config(&self.config, &self.locale) {
            Ok(validated) => match validated.save_atomic(self.paths.config_file()) {
                Ok(()) => {
                    self.config = validated;
                    self.settings_draft = SettingsFormInput::from_config(&self.config);
                    self.settings_error = None;
                    self.settings_status = ViewStatus::Ready;
                    self.settings_saved = true;
                    true
                }
                Err(err) => {
                    self.settings_error = Some(UiErrorBanner::from_core_error(&err, &self.locale));
                    false
                }
            },
            Err(banner) => {
                self.settings_error = Some(banner);
                false
            }
        }
    }

    /// Reloads `config.toml` from disk on retry.
    pub fn retry_load_settings(&mut self) {
        self.settings_saved = false;
        match LauncherConfig::load_or_create(self.paths.config_file()) {
            Ok(cfg) => {
                self.config = cfg;
                self.settings_draft = SettingsFormInput::from_config(&self.config);
                self.settings_error = None;
                self.settings_status = ViewStatus::Ready;
            }
            Err(err) => {
                self.settings_error = Some(UiErrorBanner::from_core_error(&err, &self.locale));
            }
        }
    }
}

/// Copies all localized strings from [`LocaleStrings`] into Slint's `I18n` global.
pub fn apply_i18n(locale: &LocaleStrings, window: &AppWindow) {
    let i18n = window.global::<I18n>();

    i18n.set_nav_home(locale.nav.home.clone().into());
    i18n.set_nav_instances(locale.nav.instances.clone().into());
    i18n.set_nav_mods(locale.nav.mods.clone().into());
    i18n.set_nav_settings(locale.nav.settings.clone().into());

    i18n.set_home_page_title(locale.home.page_title.clone().into());
    i18n.set_home_hero_title(locale.home.hero_title.clone().into());
    i18n.set_home_hero_subtitle(locale.home.hero_subtitle.clone().into());
    i18n.set_home_active_instance_label(locale.home.active_instance_label.clone().into());
    i18n.set_home_no_active_instance(locale.home.no_active_instance.clone().into());
    i18n.set_home_minecraft_version_label(locale.home.minecraft_version_label.clone().into());
    i18n.set_home_loader_label(locale.home.loader_label.clone().into());
    i18n.set_home_java_status_label(locale.home.java_status_label.clone().into());
    i18n.set_home_java_ready(locale.home.java_ready.clone().into());
    i18n.set_home_java_auto_notice(locale.home.java_auto_notice.clone().into());
    i18n.set_home_account_status_label(locale.home.account_status_label.clone().into());
    i18n.set_home_account_verified(locale.home.account_verified.clone().into());
    i18n.set_home_account_unverified_hint(locale.home.account_unverified_hint.clone().into());
    i18n.set_home_launch_status_ready(locale.home.launch_status_ready.clone().into());
    i18n.set_home_launch_status_preparing(locale.home.launch_status_preparing.clone().into());

    i18n.set_instances_page_title(locale.instances.page_title.clone().into());
    i18n.set_instances_page_subtitle(locale.instances.page_subtitle.clone().into());
    i18n.set_instances_create_button(locale.instances.create_button.clone().into());
    i18n.set_instances_duplicate_button(locale.instances.duplicate_button.clone().into());
    i18n.set_instances_delete_button(locale.instances.delete_button.clone().into());
    i18n.set_instances_empty_title(locale.instances.empty_title.clone().into());
    i18n.set_instances_empty_description(locale.instances.empty_description.clone().into());
    i18n.set_instances_empty_cta(locale.instances.empty_cta.clone().into());
    i18n.set_instances_delete_confirm_title(locale.instances.delete_confirm_title.clone().into());
    i18n.set_instances_delete_confirm_message(
        locale.instances.delete_confirm_message.clone().into(),
    );
    i18n.set_instances_running_badge(locale.instances.running_badge.clone().into());

    i18n.set_mods_page_title(locale.mods.page_title.clone().into());
    i18n.set_mods_page_subtitle(locale.mods.page_subtitle.clone().into());
    i18n.set_mods_search_placeholder(locale.mods.search_placeholder.clone().into());
    i18n.set_mods_search_button(locale.mods.search_button.clone().into());
    i18n.set_mods_clear_filters(locale.mods.clear_filters.clone().into());
    i18n.set_mods_install_button(locale.mods.install_button.clone().into());
    i18n.set_mods_installed_badge(locale.mods.installed_badge.clone().into());
    i18n.set_mods_empty_title(locale.mods.empty_title.clone().into());
    i18n.set_mods_empty_description(locale.mods.empty_description.clone().into());
    i18n.set_mods_empty_cta(locale.mods.empty_cta.clone().into());
    i18n.set_mods_stage_notice(locale.mods.stage_notice.clone().into());

    i18n.set_settings_page_title(locale.settings.page_title.clone().into());
    i18n.set_settings_page_subtitle(locale.settings.page_subtitle.clone().into());
    i18n.set_settings_language_label(locale.settings.language_label.clone().into());
    i18n.set_settings_azure_client_id_label(locale.settings.azure_client_id_label.clone().into());
    i18n.set_settings_azure_client_id_placeholder(
        locale.settings.azure_client_id_placeholder.clone().into(),
    );
    i18n.set_settings_azure_client_id_hint(locale.settings.azure_client_id_hint.clone().into());
    i18n.set_settings_azure_client_id_missing(
        locale.settings.azure_client_id_missing.clone().into(),
    );
    i18n.set_settings_jvm_min_mb_label(locale.settings.jvm_min_mb_label.clone().into());
    i18n.set_settings_jvm_max_mb_label(locale.settings.jvm_max_mb_label.clone().into());
    i18n.set_settings_jvm_extra_args_label(locale.settings.jvm_extra_args_label.clone().into());
    i18n.set_settings_instances_dir_label(locale.settings.instances_dir_label.clone().into());
    i18n.set_settings_instances_dir_default(locale.settings.instances_dir_default.clone().into());
    i18n.set_settings_max_concurrent_downloads_label(
        locale
            .settings
            .max_concurrent_downloads_label
            .clone()
            .into(),
    );
    i18n.set_settings_save_button(locale.settings.save_button.clone().into());
    i18n.set_settings_saved_message(locale.settings.saved_message.clone().into());

    i18n.set_states_loading_title(locale.states.loading_title.clone().into());
    i18n.set_states_loading_message(locale.states.loading_message.clone().into());
    i18n.set_states_empty_title(locale.states.empty_title.clone().into());
    i18n.set_states_empty_message(locale.states.empty_message.clone().into());
    i18n.set_states_empty_action(locale.states.empty_action.clone().into());
    i18n.set_states_error_title(locale.states.error_title.clone().into());
    i18n.set_states_error_fix_label(locale.states.error_fix_label.clone().into());
    i18n.set_states_error_config_message(locale.states.error_config_message.clone().into());
    i18n.set_states_error_config_fix(locale.states.error_config_fix.clone().into());
    i18n.set_states_error_missing_azure_title(
        locale.states.error_missing_azure_title.clone().into(),
    );
    i18n.set_states_error_missing_azure_message(
        locale.states.error_missing_azure_message.clone().into(),
    );
    i18n.set_states_error_missing_azure_fix(locale.states.error_missing_azure_fix.clone().into());
    i18n.set_states_retry_label(locale.states.retry_label.clone().into());

    i18n.set_common_app_name(locale.common.app_name.clone().into());
    i18n.set_common_play(locale.common.play.clone().into());
    i18n.set_common_preparing(locale.common.preparing.clone().into());
    i18n.set_common_cancel(locale.common.cancel.clone().into());
    i18n.set_common_confirm_delete(locale.common.confirm_delete.clone().into());
    i18n.set_common_save_changes(locale.common.save_changes.clone().into());
    i18n.set_common_retry(locale.common.retry.clone().into());
    i18n.set_common_ready(locale.common.ready.clone().into());
    i18n.set_common_not_signed_in(locale.common.not_signed_in.clone().into());
    i18n.set_common_sign_in_microsoft(locale.common.sign_in_microsoft.clone().into());
    i18n.set_common_create_instance(locale.common.create_instance.clone().into());
    i18n.set_common_install_mod(locale.common.install_mod.clone().into());
    i18n.set_common_clear_filters(locale.common.clear_filters.clone().into());

    i18n.set_legal_non_affiliation(locale.legal.non_affiliation.clone().into());
}

/// Synchronizes Rust [`AppState`] fields into [`AppWindow`] properties.
pub fn sync_window(state: &AppState, window: &AppWindow) {
    window.set_active_tab(state.active_tab);
    window.set_app_version(SharedString::from(concat!("v", env!("CARGO_PKG_VERSION"))));
    window.set_locale_badge(SharedString::from(if state.config.language == "vi" {
        "vi-VN"
    } else {
        state.config.language.as_str()
    }));

    match &state.account {
        Some(acc) => {
            window.set_account_name(acc.username.clone().into());
            window.set_account_subtitle(if acc.entitlement_verified {
                state.locale.home.account_verified.clone().into()
            } else {
                state.locale.home.account_unverified_hint.clone().into()
            });
            window.set_account_verified(acc.entitlement_verified);
        }
        None => {
            window.set_account_name(state.locale.common.not_signed_in.clone().into());
            window.set_account_subtitle(state.locale.common.sign_in_microsoft.clone().into());
            window.set_account_verified(false);
        }
    }

    // Home view sync
    window.set_home_view_state(state.home_status.as_slint_str().into());
    window.set_home_status_pill(state.locale.common.ready.clone().into());
    let ram_summary = format!(
        "-Xms{}M -Xmx{}M",
        state.config.jvm_memory.min_mb, state.config.jvm_memory.max_mb
    );
    window.set_home_ram_summary(ram_summary.into());

    if let Some(inst) = state.active_instance() {
        let java_str = inst
            .java_major_version
            .map(|v| format!("Java {v}"))
            .unwrap_or_else(|| state.locale.home.java_ready.clone());
        let meta = format!("{} • {} • G1GC", inst.name, java_str);
        window.set_home_active_instance_name(inst.name.clone().into());
        window.set_home_active_instance_meta(meta.into());
    } else {
        window.set_home_active_instance_name(state.locale.home.no_active_instance.clone().into());
        window.set_home_active_instance_meta(state.locale.home.no_active_instance.clone().into());
    }

    window.set_home_is_preparing(state.home_preparing);
    window.set_home_launch_note(state.home_launch_note.clone().into());
    if let Some(err) = &state.home_error {
        window.set_home_error_title(err.title.clone().into());
        window.set_home_error_message(err.message.clone().into());
        window.set_home_error_fix(err.fix_hint.clone().into());
        window.set_home_error_retryable(err.retryable);
    } else {
        window.set_home_error_title(SharedString::default());
        window.set_home_error_message(SharedString::default());
        window.set_home_error_fix(SharedString::default());
        window.set_home_error_retryable(true);
    }

    // Instances view sync
    window.set_instances_view_state(state.instances_status.as_slint_str().into());
    window.set_selected_instance_id(
        state
            .selected_instance_id
            .clone()
            .unwrap_or_default()
            .into(),
    );
    let instance_cards: Vec<InstanceCardItem> = state
        .instances
        .iter()
        .map(|inst| InstanceCardItem {
            id: inst.id.clone().into(),
            name: inst.name.clone().into(),
            minecraft_version: inst.minecraft_version.clone().into(),
            loader: inst.loader.as_str().into(),
            java_version: inst
                .java_major_version
                .map(|v| format!("Java {v}"))
                .unwrap_or_else(|| state.locale.home.java_ready.clone())
                .into(),
            is_running: false,
        })
        .collect();
    window.set_instances(ModelRc::new(VecModel::from(instance_cards)));
    window.set_instances_notice(state.instances_notice.clone().into());
    if let Some(err) = &state.instances_error {
        window.set_instances_error_title(err.title.clone().into());
        window.set_instances_error_message(err.message.clone().into());
        window.set_instances_error_fix(err.fix_hint.clone().into());
    } else {
        window.set_instances_error_title(SharedString::default());
        window.set_instances_error_message(SharedString::default());
        window.set_instances_error_fix(SharedString::default());
    }

    // Mods view sync
    window.set_mods_view_state(state.mods_status.as_slint_str().into());
    let mod_cards: Vec<ModCardItem> = state
        .mods
        .iter()
        .map(|m| ModCardItem {
            id: m.id.clone().into(),
            title: m.title.clone().into(),
            summary: m.summary.clone().into(),
            loader: m.loader.clone().into(),
            installed: false,
        })
        .collect();
    window.set_mods(ModelRc::new(VecModel::from(mod_cards)));
    if let Some(err) = &state.mods_error {
        window.set_mods_error_title(err.title.clone().into());
        window.set_mods_error_message(err.message.clone().into());
        window.set_mods_error_fix(err.fix_hint.clone().into());
    } else {
        window.set_mods_error_title(SharedString::default());
        window.set_mods_error_message(SharedString::default());
        window.set_mods_error_fix(SharedString::default());
    }

    // Settings view sync (from draft so unsaved edits survive tab switches)
    window.set_settings_language(state.settings_draft.language.clone().into());
    window.set_settings_azure_client_id(state.settings_draft.azure_client_id.clone().into());
    window.set_settings_jvm_min_mb(state.settings_draft.jvm_min_mb.clone().into());
    window.set_settings_jvm_max_mb(state.settings_draft.jvm_max_mb.clone().into());
    window.set_settings_jvm_extra_args(state.config.jvm_memory.extra_args.join(" ").into());
    window.set_settings_instances_dir(state.settings_draft.instances_dir.clone().into());
    window.set_settings_max_concurrent_downloads(
        state.settings_draft.max_concurrent_downloads.clone().into(),
    );
    sync_settings_feedback(state, window);

    // Confirm modal sync
    if let Some((_, name)) = &state.pending_delete_instance {
        window.set_confirm_modal_open(true);
        window.set_confirm_modal_title(state.locale.instances.delete_confirm_title.clone().into());
        window.set_confirm_modal_message(
            format!("{name}: {}", state.locale.instances.delete_confirm_message).into(),
        );
    } else {
        window.set_confirm_modal_open(false);
        window.set_confirm_modal_title(SharedString::default());
        window.set_confirm_modal_message(SharedString::default());
    }
}

/// Updates only Settings status/error feedback without overwriting live input fields.
pub fn sync_settings_feedback(state: &AppState, window: &AppWindow) {
    window.set_settings_view_state(state.settings_status.as_slint_str().into());
    window.set_settings_is_saving(false);
    window.set_settings_save_succeeded(state.settings_saved);
    if let Some(err) = &state.settings_error {
        window.set_settings_error_title(err.title.clone().into());
        window.set_settings_error_message(err.message.clone().into());
        window.set_settings_error_fix(err.fix_hint.clone().into());
    } else {
        window.set_settings_error_title(SharedString::default());
        window.set_settings_error_message(SharedString::default());
        window.set_settings_error_fix(SharedString::default());
    }
}

/// Thin controller wiring `AppWindow` callbacks to [`AppState`] without business logic in `.slint`.
pub struct AppController {
    state: Rc<RefCell<AppState>>,
}

impl AppController {
    /// Applies translations, syncs initial state, and connects all UI callbacks.
    pub fn bind(window: &AppWindow, initial_state: AppState) -> Self {
        apply_i18n(&initial_state.locale, window);
        sync_window(&initial_state, window);

        let state = Rc::new(RefCell::new(initial_state));

        {
            let state_ref = Rc::clone(&state);
            let weak = window.as_weak();
            window.on_tab_selected(move |idx| {
                let mut guard = state_ref.borrow_mut();
                guard.set_active_tab(idx);
                if let Some(win) = weak.upgrade() {
                    sync_window(&guard, &win);
                }
            });
        }

        {
            let state_ref = Rc::clone(&state);
            let weak = window.as_weak();
            window.on_account_clicked(move || {
                let mut guard = state_ref.borrow_mut();
                guard.set_active_tab(3);
                if let Some(win) = weak.upgrade() {
                    sync_window(&guard, &win);
                }
            });
        }

        {
            let state_ref = Rc::clone(&state);
            let weak = window.as_weak();
            window.on_play_clicked(move || {
                let mut guard = state_ref.borrow_mut();
                let auth = StubAuthService;
                guard.trigger_play(&auth);
                if let Some(win) = weak.upgrade() {
                    sync_window(&guard, &win);
                }
            });
        }

        {
            let state_ref = Rc::clone(&state);
            let weak = window.as_weak();
            window.on_home_retry_clicked(move || {
                let mut guard = state_ref.borrow_mut();
                guard.retry_home();
                if let Some(win) = weak.upgrade() {
                    sync_window(&guard, &win);
                }
            });
        }

        {
            let state_ref = Rc::clone(&state);
            let weak = window.as_weak();
            window.on_create_instance_clicked(move || {
                let mut guard = state_ref.borrow_mut();
                guard.create_stage1_instance();
                if let Some(win) = weak.upgrade() {
                    sync_window(&guard, &win);
                }
            });
        }

        {
            let state_ref = Rc::clone(&state);
            let weak = window.as_weak();
            window.on_select_instance_clicked(move |id| {
                let mut guard = state_ref.borrow_mut();
                guard.select_instance(id.as_str());
                if let Some(win) = weak.upgrade() {
                    sync_window(&guard, &win);
                }
            });
        }

        {
            let state_ref = Rc::clone(&state);
            let weak = window.as_weak();
            window.on_duplicate_instance_clicked(move |id| {
                let mut guard = state_ref.borrow_mut();
                guard.duplicate_instance(id.as_str());
                if let Some(win) = weak.upgrade() {
                    sync_window(&guard, &win);
                }
            });
        }

        {
            let state_ref = Rc::clone(&state);
            let weak = window.as_weak();
            window.on_request_delete_instance(move |id, name| {
                let mut guard = state_ref.borrow_mut();
                guard.request_delete_instance(id.as_str(), name.as_str());
                if let Some(win) = weak.upgrade() {
                    sync_window(&guard, &win);
                }
            });
        }

        {
            let state_ref = Rc::clone(&state);
            let weak = window.as_weak();
            window.on_confirm_delete_accepted(move || {
                let mut guard = state_ref.borrow_mut();
                guard.confirm_delete_instance();
                if let Some(win) = weak.upgrade() {
                    sync_window(&guard, &win);
                }
            });
        }

        {
            let state_ref = Rc::clone(&state);
            let weak = window.as_weak();
            window.on_confirm_delete_cancelled(move || {
                let mut guard = state_ref.borrow_mut();
                guard.cancel_delete_instance();
                if let Some(win) = weak.upgrade() {
                    sync_window(&guard, &win);
                }
            });
        }

        {
            let state_ref = Rc::clone(&state);
            let weak = window.as_weak();
            window.on_instances_retry_clicked(move || {
                let mut guard = state_ref.borrow_mut();
                guard.instances_error = None;
                guard.instances_status = if guard.instances.is_empty() {
                    ViewStatus::Empty
                } else {
                    ViewStatus::Ready
                };
                if let Some(win) = weak.upgrade() {
                    sync_window(&guard, &win);
                }
            });
        }

        {
            let state_ref = Rc::clone(&state);
            let weak = window.as_weak();
            window.on_search_mods_clicked(move |query| {
                let mut guard = state_ref.borrow_mut();
                let client = StubModrinthClient;
                guard.search_mods(query.as_str(), &client);
                if let Some(win) = weak.upgrade() {
                    sync_window(&guard, &win);
                }
            });
        }

        {
            let state_ref = Rc::clone(&state);
            let weak = window.as_weak();
            window.on_clear_mod_filters_clicked(move || {
                let mut guard = state_ref.borrow_mut();
                guard.clear_mod_filters();
                if let Some(win) = weak.upgrade() {
                    sync_window(&guard, &win);
                }
            });
        }

        {
            let state_ref = Rc::clone(&state);
            let weak = window.as_weak();
            window.on_mods_retry_clicked(move || {
                let mut guard = state_ref.borrow_mut();
                guard.clear_mod_filters();
                if let Some(win) = weak.upgrade() {
                    sync_window(&guard, &win);
                }
            });
        }

        {
            let state_ref = Rc::clone(&state);
            let weak = window.as_weak();
            window.on_install_mod_clicked(move |mod_id| {
                let mut guard = state_ref.borrow_mut();
                let client = StubModrinthClient;
                guard.search_mods(mod_id.as_str(), &client);
                if let Some(win) = weak.upgrade() {
                    sync_window(&guard, &win);
                }
            });
        }

        {
            let state_ref = Rc::clone(&state);
            let weak = window.as_weak();
            window.on_save_settings_clicked(move || {
                let Some(win) = weak.upgrade() else {
                    return;
                };
                let form = SettingsFormInput {
                    language: win.get_settings_language().to_string(),
                    azure_client_id: win.get_settings_azure_client_id().to_string(),
                    jvm_min_mb: win.get_settings_jvm_min_mb().to_string(),
                    jvm_max_mb: win.get_settings_jvm_max_mb().to_string(),
                    instances_dir: win.get_settings_instances_dir().to_string(),
                    max_concurrent_downloads: win
                        .get_settings_max_concurrent_downloads()
                        .to_string(),
                };
                let mut guard = state_ref.borrow_mut();
                if guard.save_settings(&form) {
                    sync_window(&guard, &win);
                } else {
                    sync_settings_feedback(&guard, &win);
                }
            });
        }

        {
            let state_ref = Rc::clone(&state);
            let weak = window.as_weak();
            window.on_settings_retry_clicked(move || {
                let mut guard = state_ref.borrow_mut();
                guard.retry_load_settings();
                if let Some(win) = weak.upgrade() {
                    sync_window(&guard, &win);
                }
            });
        }

        Self { state }
    }

    /// Returns a shared handle to the underlying presentation state.
    pub fn state(&self) -> &Rc<RefCell<AppState>> {
        &self.state
    }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]
mod tests {
    use std::fs;
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::*;

    static UI_TEST_SEQ: AtomicU64 = AtomicU64::new(0);

    fn isolated_paths() -> (PathBuf, LauncherPaths) {
        let seq = UI_TEST_SEQ.fetch_add(1, Ordering::Relaxed);
        let root =
            std::env::temp_dir().join(format!("picocraft_ui_test_{}_{}", std::process::id(), seq));
        let paths = LauncherPaths::with_base_dir(root.clone(), None);
        (root, paths)
    }

    #[test]
    fn i18n_and_view_status_transitions_work_without_panics() {
        let (root, paths) = isolated_paths();
        let locale = LocaleStrings::load_vietnamese().unwrap();
        let config = LauncherConfig::default_g1gc();

        let mut state = AppState::new(locale.clone(), paths, config, None);
        assert_eq!(state.home_status, ViewStatus::Ready);
        assert_eq!(state.instances_status, ViewStatus::Ready);
        assert_eq!(state.mods_status, ViewStatus::Empty);
        assert_eq!(state.settings_status, ViewStatus::Ready);
        assert_eq!(ViewStatus::Loading.as_slint_str(), "loading");

        // Loading state transitions cleanly per tab without idle timers
        state.begin_loading(0);
        assert_eq!(state.home_status, ViewStatus::Loading);
        state.retry_home();
        assert_eq!(state.home_status, ViewStatus::Ready);

        // Trigger play without Azure Client ID -> transitions Home to Error with actionable fix
        let auth = StubAuthService;
        state.trigger_play(&auth);
        assert_eq!(state.home_status, ViewStatus::Error);
        let err = state.home_error.as_ref().unwrap();
        assert_eq!(err.title, locale.states.error_missing_azure_title);
        assert_eq!(err.message, locale.states.error_missing_azure_message);
        assert_eq!(err.fix_hint, locale.states.error_missing_azure_fix);
        assert!(err.retryable);

        // Retry restores Ready
        state.retry_home();
        assert_eq!(state.home_status, ViewStatus::Ready);
        assert!(state.home_error.is_none());

        // Delete last instance via confirm modal -> transitions Home & Instances to Empty
        state.request_delete_instance("vanilla-1.21.4", "Vanilla 1.21.4");
        assert!(state.pending_delete_instance.is_some());
        state.confirm_delete_instance();
        assert_eq!(state.instances_status, ViewStatus::Empty);
        assert_eq!(state.home_status, ViewStatus::Empty);

        // Creating an instance restores Ready
        state.create_stage1_instance();
        assert_eq!(state.instances_status, ViewStatus::Ready);
        assert_eq!(state.home_status, ViewStatus::Ready);

        // Modrinth search stub surfaces Stage-6 info banner as Error state, then clears to Empty
        let modrinth = StubModrinthClient;
        state.search_mods("sodium", &modrinth);
        assert_eq!(state.mods_status, ViewStatus::Error);
        assert!(state.mods_error.is_some());
        state.clear_mod_filters();
        assert_eq!(state.mods_status, ViewStatus::Empty);
        assert!(state.mods_error.is_none());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn settings_validation_maps_invalid_inputs_to_error_banner_and_saves_valid_config() {
        let (root, paths) = isolated_paths();
        let locale = LocaleStrings::load_vietnamese().unwrap();
        let config = LauncherConfig::default_g1gc();
        let mut state = AppState::new(locale.clone(), paths.clone(), config, None);

        // Non-numeric RAM bound produces localized UiErrorBanner and preserves unsaved inputs
        let invalid_numeric = SettingsFormInput {
            language: "vi".to_owned(),
            azure_client_id: "pending-client-id".to_owned(),
            jvm_min_mb: "abc".to_owned(),
            jvm_max_mb: "2560".to_owned(),
            instances_dir: "D:\\CustomInstances".to_owned(),
            max_concurrent_downloads: "4".to_owned(),
        };
        assert!(!state.save_settings(&invalid_numeric));
        let banner = state.settings_error.as_ref().unwrap();
        assert_eq!(banner.message, locale.states.error_config_message);
        assert_eq!(banner.fix_hint, locale.states.error_config_fix);
        assert_eq!(state.settings_draft, invalid_numeric);
        assert_eq!(state.config.jvm_memory.min_mb, 512);

        // Out-of-range memory (min > max) maps CoreError::ConfigValidation and preserves inputs
        let invalid_bounds = SettingsFormInput {
            language: "vi".to_owned(),
            azure_client_id: "pending-client-id".to_owned(),
            jvm_min_mb: "4096".to_owned(),
            jvm_max_mb: "2048".to_owned(),
            instances_dir: "D:\\CustomInstances".to_owned(),
            max_concurrent_downloads: "4".to_owned(),
        };
        assert!(!state.save_settings(&invalid_bounds));
        let banner = state.settings_error.as_ref().unwrap();
        assert!(banner.message.contains(&locale.states.error_config_message));
        assert_eq!(state.settings_draft, invalid_bounds);

        // Valid config saves atomically to disk
        let valid = SettingsFormInput {
            language: "vi".to_owned(),
            azure_client_id: "11111111-2222-3333-4444-555555555555".to_owned(),
            jvm_min_mb: "512".to_owned(),
            jvm_max_mb: "2560".to_owned(),
            instances_dir: String::new(),
            max_concurrent_downloads: "6".to_owned(),
        };
        assert!(state.save_settings(&valid));
        assert!(state.settings_saved);
        assert!(state.settings_error.is_none());
        assert_eq!(state.config.max_concurrent_downloads, 6);
        assert!(paths.config_file().exists());

        let _ = fs::remove_dir_all(&root);
    }
}
