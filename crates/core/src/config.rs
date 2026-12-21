use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::CoreError;
use crate::fs_util::atomic_write;

/// JVM memory and garbage collection settings for launched Minecraft processes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JvmMemoryConfig {
    pub min_mb: u32,
    pub max_mb: u32,
    pub extra_args: Vec<String>,
}

impl JvmMemoryConfig {
    /// Returns conservative G1GC defaults targeting `< 4 GB` total game + launcher RAM.
    pub fn default_g1gc() -> Self {
        Self {
            min_mb: 512,
            max_mb: 2560,
            extra_args: vec![
                "-XX:+UseG1GC".to_owned(),
                "-XX:+ParallelRefProcEnabled".to_owned(),
                "-XX:MaxGCPauseMillis=200".to_owned(),
                "-XX:+UnlockExperimentalVMOptions".to_owned(),
                "-XX:+DisableExplicitGC".to_owned(),
                "-XX:G1NewSizePercent=30".to_owned(),
                "-XX:G1MaxNewSizePercent=40".to_owned(),
                "-XX:G1HeapRegionSize=8M".to_owned(),
                "-XX:G1ReservePercent=20".to_owned(),
                "-XX:G1HeapWastePercent=5".to_owned(),
                "-XX:G1MixedGCCountTarget=4".to_owned(),
                "-XX:InitiatingHeapOccupancyPercent=15".to_owned(),
                "-XX:G1MixedGCLiveThresholdPercent=90".to_owned(),
                "-XX:G1RSetUpdatingPauseTimePercent=5".to_owned(),
                "-XX:SurvivorRatio=32".to_owned(),
                "-XX:+PerfDisableSharedMem".to_owned(),
                "-XX:MaxTenuringThreshold=1".to_owned(),
            ],
        }
    }
}

impl Default for JvmMemoryConfig {
    fn default() -> Self {
        Self::default_g1gc()
    }
}

/// Top-level launcher configuration persisted as TOML.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LauncherConfig {
    pub language: String,
    pub azure_client_id: Option<String>,
    pub instances_dir: Option<PathBuf>,
    pub jvm_memory: JvmMemoryConfig,
    pub max_concurrent_downloads: usize,
}

impl LauncherConfig {
    /// Creates a new configuration with Vietnamese defaults and tuned G1GC flags.
    pub fn default_g1gc() -> Self {
        Self {
            language: "vi".to_owned(),
            azure_client_id: None,
            instances_dir: None,
            jvm_memory: JvmMemoryConfig::default_g1gc(),
            max_concurrent_downloads: 4,
        }
    }

    /// Returns `true` when a non-empty Azure AD Application (client) ID is configured.
    pub fn has_azure_client_id(&self) -> bool {
        self.azure_client_id
            .as_deref()
            .is_some_and(|id| !id.trim().is_empty())
    }

    /// Validates all configuration bounds before saving or using values.
    pub fn validate(&self) -> Result<(), CoreError> {
        if self.language.trim().is_empty() {
            return Err(CoreError::ConfigValidation(
                "language must not be empty".to_owned(),
            ));
        }

        if self.jvm_memory.min_mb < 256 {
            return Err(CoreError::ConfigValidation(
                "jvm_memory.min_mb must be at least 256 MB".to_owned(),
            ));
        }

        if self.jvm_memory.min_mb > self.jvm_memory.max_mb {
            return Err(CoreError::ConfigValidation(
                "jvm_memory.min_mb must not exceed jvm_memory.max_mb".to_owned(),
            ));
        }

        if !(1..=8).contains(&self.max_concurrent_downloads) {
            return Err(CoreError::ConfigValidation(
                "max_concurrent_downloads must be within 1..=8".to_owned(),
            ));
        }

        if let Some(dir) = &self.instances_dir
            && dir.as_os_str().is_empty()
        {
            return Err(CoreError::ConfigValidation(
                "instances_dir cannot be an empty path".to_owned(),
            ));
        }

        Ok(())
    }

    /// Loads `path` as TOML and validates it, or creates and atomically saves defaults if absent.
    pub fn load_or_create(path: &Path) -> Result<Self, CoreError> {
        match fs::read_to_string(path) {
            Ok(raw) => {
                let parsed: Self = toml::from_str(&raw)?;
                parsed.validate()?;
                tracing::debug!(path = %path.display(), "loaded launcher config");
                Ok(parsed)
            }
            Err(err) if err.kind() == ErrorKind::NotFound => {
                let defaults = Self::default_g1gc();
                defaults.save_atomic(path)?;
                tracing::debug!(path = %path.display(), "created default launcher config");
                Ok(defaults)
            }
            Err(source) => Err(CoreError::Io {
                path: path.to_path_buf(),
                source,
            }),
        }
    }

    /// Validates and atomically writes this configuration to `path` as pretty TOML.
    pub fn save_atomic(&self, path: &Path) -> Result<(), CoreError> {
        self.validate()?;
        let serialized = toml::to_string_pretty(self)?;
        atomic_write(path, serialized.as_bytes())
    }
}

impl Default for LauncherConfig {
    fn default() -> Self {
        Self::default_g1gc()
    }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]
mod tests {
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::*;

    static TEST_DIR_SEQ: AtomicU64 = AtomicU64::new(0);

    fn isolated_config_path() -> (PathBuf, PathBuf) {
        let seq = TEST_DIR_SEQ.fetch_add(1, Ordering::Relaxed);
        let root =
            std::env::temp_dir().join(format!("picocraft_cfg_test_{}_{}", std::process::id(), seq));
        let cfg = root.join("config.toml");
        (root, cfg)
    }

    #[test]
    fn default_g1gc_has_expected_memory_and_concurrency() {
        let cfg = LauncherConfig::default_g1gc();
        assert_eq!(cfg.language, "vi");
        assert_eq!(cfg.jvm_memory.min_mb, 512);
        assert_eq!(cfg.jvm_memory.max_mb, 2560);
        assert!(
            cfg.jvm_memory
                .extra_args
                .iter()
                .any(|a| a == "-XX:+UseG1GC")
        );
        assert_eq!(cfg.max_concurrent_downloads, 4);
        assert!(!cfg.has_azure_client_id());
        assert!(cfg.validate().is_ok());
    }

    #[test]
    fn validate_rejects_invalid_bounds() {
        let mut low_min = LauncherConfig::default_g1gc();
        low_min.jvm_memory.min_mb = 128;
        assert!(matches!(
            low_min.validate(),
            Err(CoreError::ConfigValidation(_))
        ));

        let mut inverted = LauncherConfig::default_g1gc();
        inverted.jvm_memory.min_mb = 3072;
        inverted.jvm_memory.max_mb = 2048;
        assert!(matches!(
            inverted.validate(),
            Err(CoreError::ConfigValidation(_))
        ));

        let mut zero_dl = LauncherConfig::default_g1gc();
        zero_dl.max_concurrent_downloads = 0;
        assert!(matches!(
            zero_dl.validate(),
            Err(CoreError::ConfigValidation(_))
        ));

        let mut too_many_dl = LauncherConfig::default_g1gc();
        too_many_dl.max_concurrent_downloads = 9;
        assert!(matches!(
            too_many_dl.validate(),
            Err(CoreError::ConfigValidation(_))
        ));
    }

    #[test]
    fn load_or_create_and_save_atomic_roundtrip() {
        let (root, cfg_path) = isolated_config_path();

        let created = LauncherConfig::load_or_create(&cfg_path).unwrap();
        assert_eq!(created, LauncherConfig::default_g1gc());
        assert!(cfg_path.exists());

        let mut updated = created;
        updated.azure_client_id = Some("11111111-2222-3333-4444-555555555555".to_owned());
        updated.instances_dir = Some(root.join("custom_instances"));
        updated.max_concurrent_downloads = 6;
        updated.save_atomic(&cfg_path).unwrap();

        let reloaded = LauncherConfig::load_or_create(&cfg_path).unwrap();
        assert_eq!(reloaded, updated);
        assert!(reloaded.has_azure_client_id());

        let entries: Vec<_> = fs::read_dir(&root)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(entries, vec!["config.toml".to_owned()]);

        let _ = fs::remove_dir_all(&root);
    }
}
