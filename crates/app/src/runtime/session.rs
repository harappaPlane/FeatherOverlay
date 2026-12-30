use std::path::Path;
use std::sync::Arc;

use domain::{AppConfig, AppState, MAX_DESKTOP_WINDOWS, ThemePalette};
use platform_win::{
    CapturedTexture, D3dContext, MediaService, MonitorCaptureHub, MonitorSnapshot,
    NotificationService, enumerate_monitors,
};
use vr_openvr::{OverlayManager, VrContext, VrInputAdapter};

use crate::command_executor::CommandExecutor;

use super::args::AppError;

/// Owns all live GPU, capture, input, and OpenVR runtime resources with a
/// strict, unwind-safe shutdown and drop order preventing compositor GPU UAF:
///
/// 1. `executor.release_all_inputs()` (in [`Self::shutdown`] / [`Drop`])
/// 2. `overlays.clear_all_textures()` (in [`Self::shutdown`] / [`Drop`])
/// 3. `overlays` drop (`DestroyOverlay` for all overlays)
/// 4. `last_desktop_texs` drop (`Arc<TripleBufferSlot>` release)
/// 5. `executor` drop (Keyboard/Wrist/DesktopBar `ID3D11Texture2D` release)
/// 6. `capture_hub` drop (WGC sessions, triple buffers, deferred queue & `D3dContext` release)
/// 7. `vr_input` drop (`IVRInput` cleanup)
/// 8. `vr_ctx` drop (last `Arc<VrContext>` -> `VR_ShutdownInternal`)
/// 9. `media_service` drop (closes command channel and joins the `feather-media` worker)
/// 10. `notification_service` drop (stops and joins the `feather-notify` worker)
/// 11. `_com_guard` drop in `runtime::run` (`RoUninitialize`)
pub(super) struct RuntimeResources {
    pub overlays: OverlayManager,
    pub last_desktop_texs: [Option<CapturedTexture>; MAX_DESKTOP_WINDOWS],
    pub executor: CommandExecutor,
    pub capture_hub: MonitorCaptureHub,
    pub vr_input: VrInputAdapter,
    pub vr_ctx: Arc<VrContext>,
    pub media_service: MediaService,
    pub notification_service: NotificationService,
    cleaned_up: bool,
}

impl RuntimeResources {
    /// Initializes OpenVR overlays/input, D3D11/WGC capture hub (0 active monitors at startup),
    /// `AppState` (0 desktop windows), and core UI textures, bundling them immediately into
    /// [`Self`] so drop order is guaranteed even on unwind.
    pub fn init(
        vr_ctx: Arc<VrContext>,
        actions_path: &Path,
        initial_cfg: AppConfig,
        initial_palette: ThemePalette,
        initial_generation: u64,
    ) -> Result<(Self, MonitorSnapshot, AppState), AppError> {
        let overlays = OverlayManager::new(Arc::clone(&vr_ctx))?;
        let vr_input = VrInputAdapter::new(&vr_ctx, actions_path)?;

        let monitors = enumerate_monitors()?;
        let adapter_idx = vr_ctx.dxgi_adapter_index();
        let d3d = match D3dContext::new_on_adapter(adapter_idx) {
            Ok(d3d) => d3d,
            Err(err) if adapter_idx.is_some() => {
                log::warn!(
                    "[d3d] D3D11CreateDevice on adapter {adapter_idx:?} failed ({err}); falling back to default adapter"
                );
                D3dContext::new()?
            }
            Err(err) => return Err(err.into()),
        };
        let mut capture_hub = MonitorCaptureHub::new(d3d);
        capture_hub.set_preferred_adapter(adapter_idx);
        let state = AppState::new(initial_cfg, monitors.layout.clone());

        let executor = CommandExecutor::new(
            capture_hub.d3d(),
            &overlays,
            initial_cfg.keyboard.layout,
            initial_cfg.keyboard.size,
            initial_palette,
            initial_generation,
        )?;
        let media_service = MediaService::new();
        let notification_service = NotificationService::new();
        let resources = Self {
            overlays,
            last_desktop_texs: [const { None }; MAX_DESKTOP_WINDOWS],
            executor,
            capture_hub,
            vr_input,
            vr_ctx,
            media_service,
            notification_service,
            cleaned_up: false,
        };
        Ok((resources, monitors, state))
    }

    /// Runs the pre-drop safety steps (release stuck Win32 inputs and detach overlay textures) once.
    pub fn shutdown(&mut self) {
        if self.cleaned_up {
            return;
        }
        self.cleaned_up = true;
        self.executor.release_all_inputs();
        if let Err(err) = self.overlays.clear_all_textures() {
            log::warn!("[overlay] clear_all_textures during shutdown failed: {err}");
        }
    }
}

impl Drop for RuntimeResources {
    fn drop(&mut self) {
        self.shutdown();
    }
}
