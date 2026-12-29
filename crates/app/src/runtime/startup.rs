use std::sync::Arc;

use domain::{AppConfig, AppState};
use platform_win::{HighResTimer, MonitorSnapshot};
use vr_openvr::{DEFAULT_RETRY_INTERVAL, VrContext, VrError};

use crate::config_watcher::ConfigWatcher;

use super::args::{AppError, CliOptions};
use super::ctrl_c::is_stop_requested;
use super::paths::resolve_runtime_path;
use super::session::RuntimeResources;

/// Fully initialized runtime state before the main loop starts.
pub(super) struct Startup {
    pub config_watcher: ConfigWatcher,
    pub timer: HighResTimer,
    pub res: RuntimeResources,
    pub monitors: MonitorSnapshot,
    pub state: AppState,
    pub initial_cfg: AppConfig,
}

/// Resolves runtime paths, connects to OpenVR, and initializes resources.
/// Returns `Ok(None)` when the command completed cleanly without running the loop.
pub(super) fn prepare(opts: &CliOptions) -> Result<Option<Startup>, AppError> {
    let config_path = resolve_runtime_path(&opts.config_path, false);
    let manifest_path = resolve_runtime_path(&opts.manifest_path, true);
    let actions_path = resolve_runtime_path(&opts.actions_path, true);

    if opts.register_manifest && !manifest_path.is_file() {
        return Err(AppError::Cli(format!(
            "manifest file not found: {}",
            manifest_path.display()
        )));
    }

    let vr_ctx = match VrContext::init_with_retry(DEFAULT_RETRY_INTERVAL, None, is_stop_requested) {
        #[allow(clippy::arc_with_non_send_sync)]
        Ok(ctx) => Arc::new(ctx),
        Err(VrError::InitCancelled) if is_stop_requested() => {
            log::info!("[app] stop requested while waiting for SteamVR; exiting cleanly");
            return Ok(None);
        }
        Err(err) => return Err(err.into()),
    };

    if opts.register_manifest {
        vr_ctx.register_manifest(&manifest_path, false)?;
        vr_ctx.set_application_auto_launch(vr_openvr::VR_OVERLAY_APP_KEY, true)?;
        log::info!(
            "[app] registered SteamVR manifest and enabled auto-launch: {}",
            manifest_path.display()
        );
        return Ok(None);
    }

    let config_watcher = ConfigWatcher::start(&config_path);
    let (initial_cfg, initial_palette, initial_generation) = {
        let bundle = config_watcher.load_bundle();
        (bundle.config, bundle.palette, bundle.theme_generation)
    };
    let timer = HighResTimer::new()?;
    let (res, monitors, state) = RuntimeResources::init(
        vr_ctx,
        &actions_path,
        initial_cfg,
        initial_palette,
        initial_generation,
    )?;
    Ok(Some(Startup {
        config_watcher,
        timer,
        res,
        monitors,
        state,
        initial_cfg,
    }))
}
