mod app_state;

#[allow(clippy::unwrap_used, clippy::expect_used, clippy::all)]
pub(crate) mod slint_generated {
    slint::include_modules!();
}

use app_state::{AppController, AppState};
use picocraft_core::{LauncherConfig, LauncherPaths, LocaleStrings};
use slint::ComponentHandle;
use tracing_subscriber::EnvFilter;
use tracing_subscriber::prelude::*;

fn init_tracing() {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    let _ = tracing_subscriber::registry()
        .with(tracing_subscriber::fmt::layer().with_filter(filter))
        .try_init();
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    init_tracing();

    if let Err(err) = slint::BackendSelector::new()
        .backend_name("winit".into())
        .renderer_name("software".into())
        .select()
    {
        tracing::warn!(error = %err, "failed to select winit-software backend; falling back to Slint default");
    }

    let locale = LocaleStrings::load_vietnamese()?;
    let paths = LauncherPaths::resolve(None)?;

    let (config, startup_config_error) = match LauncherConfig::load_or_create(paths.config_file()) {
        Ok(cfg) => (cfg, None),
        Err(err) => {
            tracing::warn!(error = %err, "invalid config at startup; falling back to G1GC defaults");
            (LauncherConfig::default_g1gc(), Some(err))
        }
    };

    let window = slint_generated::AppWindow::new()?;
    let initial_state = AppState::new(locale, paths, config, startup_config_error);
    let controller = AppController::bind(&window, initial_state);

    tracing::info!(
        active_instance = ?controller.state().borrow().selected_instance_id,
        "PicoCraft Launcher UI initialized (winit-software)"
    );
    window.run()?;
    Ok(())
}
