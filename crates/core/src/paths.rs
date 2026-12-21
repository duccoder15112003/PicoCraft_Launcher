use std::path::{Path, PathBuf};

use directories::ProjectDirs;

use crate::config::LauncherConfig;
use crate::error::CoreError;

/// Resolved OS-standard directory layout for PicoCraft Launcher.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LauncherPaths {
    config_dir: PathBuf,
    data_dir: PathBuf,
    cache_dir: PathBuf,
    config_file: PathBuf,
    instances_dir: PathBuf,
    logs_dir: PathBuf,
    java_dir: PathBuf,
}

impl LauncherPaths {
    /// Resolves OS-standard application directories using `directories::ProjectDirs`.
    ///
    /// Uses `config_instances_dir` when provided, otherwise `<data_dir>/instances`.
    pub fn resolve(config_instances_dir: Option<&Path>) -> Result<Self, CoreError> {
        let proj = ProjectDirs::from("io", "picocraft", "PicoCraftLauncher")
            .ok_or(CoreError::UnavailableDirectory("ProjectDirs"))?;

        let config_dir = proj.config_dir().to_path_buf();
        let data_dir = proj.data_local_dir().to_path_buf();
        let cache_dir = proj.cache_dir().to_path_buf();

        Ok(Self::from_roots(
            config_dir,
            data_dir,
            cache_dir,
            config_instances_dir,
        ))
    }

    /// Creates an isolated directory layout rooted at `base` for deterministic tests.
    pub fn with_base_dir(base: PathBuf, config_instances_dir: Option<&Path>) -> Self {
        let config_dir = base.join("config");
        let data_dir = base.join("data");
        let cache_dir = base.join("cache");
        Self::from_roots(config_dir, data_dir, cache_dir, config_instances_dir)
    }

    fn from_roots(
        config_dir: PathBuf,
        data_dir: PathBuf,
        cache_dir: PathBuf,
        config_instances_dir: Option<&Path>,
    ) -> Self {
        let config_file = config_dir.join("config.toml");
        let instances_dir = config_instances_dir
            .map(Path::to_path_buf)
            .unwrap_or_else(|| data_dir.join("instances"));
        let logs_dir = data_dir.join("logs");
        let java_dir = data_dir.join("java");

        Self {
            config_dir,
            data_dir,
            cache_dir,
            config_file,
            instances_dir,
            logs_dir,
            java_dir,
        }
    }

    /// Resolves the active instances directory for `config`, falling back to `<data_dir>/instances`.
    pub fn resolve_instances_dir(&self, config: &LauncherConfig) -> PathBuf {
        config
            .instances_dir
            .clone()
            .unwrap_or_else(|| self.data_dir.join("instances"))
    }

    /// Root configuration directory.
    pub fn config_dir(&self) -> &Path {
        &self.config_dir
    }

    /// Root local application data directory.
    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    /// Path to `config.toml`.
    pub fn config_file(&self) -> &Path {
        &self.config_file
    }

    /// Path to the instances root directory.
    pub fn instances_dir(&self) -> &Path {
        &self.instances_dir
    }

    /// Path to the download/metadata cache directory.
    pub fn cache_dir(&self) -> &Path {
        &self.cache_dir
    }

    /// Path to the launcher and game logs directory.
    pub fn logs_dir(&self) -> &Path {
        &self.logs_dir
    }

    /// Path to managed Java runtime installations.
    pub fn java_dir(&self) -> &Path {
        &self.java_dir
    }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]
mod tests {
    use super::*;

    #[test]
    fn with_base_dir_builds_expected_subpaths() {
        let base = PathBuf::from("test_root");
        let paths = LauncherPaths::with_base_dir(base.clone(), None);

        assert_eq!(paths.config_file(), base.join("config").join("config.toml"));
        assert_eq!(paths.instances_dir(), base.join("data").join("instances"));
        assert_eq!(paths.cache_dir(), base.join("cache"));
        assert_eq!(paths.logs_dir(), base.join("data").join("logs"));
        assert_eq!(paths.java_dir(), base.join("data").join("java"));
    }

    #[test]
    fn resolve_instances_dir_honors_config_override() {
        let base = PathBuf::from("test_root");
        let paths = LauncherPaths::with_base_dir(base.clone(), None);

        let mut cfg = LauncherConfig::default_g1gc();
        assert_eq!(
            paths.resolve_instances_dir(&cfg),
            base.join("data").join("instances")
        );

        let override_dir = PathBuf::from("custom_instances_dir");
        cfg.instances_dir = Some(override_dir.clone());
        assert_eq!(paths.resolve_instances_dir(&cfg), override_dir);

        let custom_paths = LauncherPaths::with_base_dir(base, Some(&override_dir));
        assert_eq!(custom_paths.instances_dir(), override_dir);
    }
}
