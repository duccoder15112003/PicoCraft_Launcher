use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use picocraft_core::LauncherConfig;

static TEST_SEQ: AtomicU64 = AtomicU64::new(0);

struct TempDirGuard {
    path: PathBuf,
}

impl TempDirGuard {
    fn new(prefix: &str) -> Result<Self, Box<dyn Error>> {
        let seq = TEST_SEQ.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("{prefix}_{}_{}", std::process::id(), seq));
        fs::create_dir_all(&path)?;
        Ok(Self { path })
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn workspace_root() -> Result<PathBuf, Box<dyn Error>> {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let root = manifest_dir
        .parent()
        .and_then(Path::parent)
        .ok_or("failed to resolve workspace root from CARGO_MANIFEST_DIR")?;
    Ok(root.to_path_buf())
}

#[test]
fn config_example_parses_validates_and_roundtrips() -> Result<(), Box<dyn Error>> {
    let root = workspace_root()?;
    let example_path = root.join("config.example.toml");
    let raw = fs::read_to_string(&example_path)?;

    let cfg: LauncherConfig = toml::from_str(&raw)?;
    cfg.validate()?;

    assert_eq!(cfg.jvm_memory.min_mb, 512);
    assert_eq!(cfg.jvm_memory.max_mb, 2560);
    assert!(
        cfg.jvm_memory
            .extra_args
            .iter()
            .any(|arg| arg == "-XX:+UseG1GC"),
        "expected G1GC flag in config.example.toml"
    );
    assert_eq!(cfg.max_concurrent_downloads, 4);

    let temp_dir = TempDirGuard::new("picocraft_stage1_accept")?;
    let target_cfg = temp_dir.path().join("config.toml");

    cfg.save_atomic(&target_cfg)?;
    let reloaded = LauncherConfig::load_or_create(&target_cfg)?;
    assert_eq!(reloaded, cfg);

    let mut entries = Vec::new();
    for entry in fs::read_dir(temp_dir.path())? {
        let name = entry?.file_name().to_string_lossy().into_owned();
        assert!(
            !name.contains(".tmp"),
            "unexpected leftover temp file: {name}"
        );
        entries.push(name);
    }
    assert_eq!(entries, vec!["config.toml".to_owned()]);

    Ok(())
}

#[test]
fn assets_md_documents_required_assets_license_and_non_affiliation() -> Result<(), Box<dyn Error>> {
    let root = workspace_root()?;
    let assets_path = root.join("ASSETS.md");
    assert!(assets_path.is_file(), "ASSETS.md must exist at repo root");

    let content = fs::read_to_string(&assets_path)?;
    assert!(
        content.contains("hero_bg.png"),
        "ASSETS.md must mention hero_bg.png"
    );
    assert!(
        content.contains("logo_mark.png"),
        "ASSETS.md must mention logo_mark.png"
    );
    assert!(
        content.contains("CC0"),
        "ASSETS.md must mention CC0 license"
    );
    assert!(
        content.contains("Mojang") && content.contains("Microsoft"),
        "ASSETS.md must include Mojang/Microsoft non-affiliation notice"
    );

    Ok(())
}

#[test]
fn all_required_skills_exist_with_valid_frontmatter() -> Result<(), Box<dyn Error>> {
    let root = workspace_root()?;
    let expected_skills = ["ui-build", "clean-code", "security", "backend"];

    for skill in expected_skills {
        let skill_path = root
            .join(".agents")
            .join("skills")
            .join(skill)
            .join("SKILL.md");
        assert!(
            skill_path.is_file(),
            "missing required skill file: {}",
            skill_path.display()
        );

        let content = fs::read_to_string(&skill_path)?;
        let normalized = content.replace("\r\n", "\n");
        let rest = normalized
            .strip_prefix("---\n")
            .ok_or_else(|| format!("{} missing opening YAML frontmatter ---", skill))?;
        let end_idx = rest
            .find("\n---\n")
            .ok_or_else(|| format!("{} missing closing YAML frontmatter ---", skill))?;
        let frontmatter = &rest[..end_idx];

        let has_matching_name = frontmatter.lines().any(|line| {
            line.trim()
                .strip_prefix("name:")
                .is_some_and(|v| v.trim().trim_matches('"').trim_matches('\'') == skill)
        });
        assert!(
            has_matching_name,
            "{} frontmatter must declare `name: {}`",
            skill_path.display(),
            skill
        );

        let has_non_empty_description = frontmatter.lines().any(|line| {
            line.trim()
                .strip_prefix("description:")
                .is_some_and(|v| !v.trim().is_empty())
        });
        assert!(
            has_non_empty_description,
            "{} frontmatter must declare non-empty `description:`",
            skill_path.display()
        );
    }

    Ok(())
}
