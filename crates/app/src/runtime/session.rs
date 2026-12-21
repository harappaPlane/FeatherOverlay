use std::path::Path;
use std::sync::Arc;

use domain::{AppConfig, AppState, ThemePalette};
use platform_win::{CapturedTexture, D3dContext, MonitorSnapshot, WgcCapturer, enumerate_monitors};
use vr_openvr::{OverlayManager, VrContext, VrInputAdapter};

use crate::command_executor::CommandExecutor;

use super::args::AppError;

/// Owns all live GPU, capture, input, and OpenVR runtime resources with a
/// strict, unwind-safe shutdown and drop order preventing compositor GPU UAF:
///
/// 1. `executor.release_all_inputs()` (in [`Self::shutdown`] / [`Drop`])
/// 2. `overlays.clear_all_textures()` (in [`Self::shutdown`] / [`Drop`])
/// 3. `overlays` drop (`DestroyOverlay` for all overlays)
/// 4. `last_desktop_tex` drop (`Arc<TripleBufferSlot>` release)
/// 5. `executor` drop (Keyboard/Wrist `ID3D11Texture2D` release)
/// 6. `capturer` drop (WGC session stop, triple buffer & `D3dContext` release)
/// 7. `vr_input` drop (`IVRInput` cleanup)
/// 8. `vr_ctx` drop (last `Arc<VrContext>` -> `VR_ShutdownInternal`)
/// 9. `_com_guard` drop in `runtime::run` (`RoUninitialize`)
pub(super) struct RuntimeResources {
    pub overlays: OverlayManager,
    pub last_desktop_tex: Option<CapturedTexture>,
    pub executor: CommandExecutor,
    pub capturer: WgcCapturer,
    pub vr_input: VrInputAdapter,
    pub vr_ctx: Arc<VrContext>,
    cleaned_up: bool,
}

impl RuntimeResources {
    /// Initializes OpenVR overlays/input, D3D11/WGC capture, `AppState`, and UI textures,
    /// bundling them immediately into [`Self`] so drop order is guaranteed even on unwind.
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
                eprintln!(
                    "[d3d] D3D11CreateDevice on adapter {adapter_idx:?} failed ({err}); falling back to default adapter"
                );
                D3dContext::new()?
            }
            Err(err) => return Err(err.into()),
        };
        let mut capturer = WgcCapturer::new(d3d, initial_cfg.performance.capture_fps);
        capturer.set_preferred_adapter(adapter_idx);
        let state = AppState::new(initial_cfg, monitors.layout.clone());

        if let Ok(hmon) = monitors.hmonitor_at(state.current_monitor_idx) {
            capturer.start_monitor(hmon)?;
        }

        let executor = CommandExecutor::new(
            capturer.d3d(),
            &overlays,
            initial_cfg.keyboard.layout,
            initial_cfg.keyboard.size,
            initial_palette,
            initial_generation,
        )?;
        let resources = Self {
            overlays,
            last_desktop_tex: None,
            executor,
            capturer,
            vr_input,
            vr_ctx,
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
        let _ = self.overlays.clear_all_textures();
    }
}

impl Drop for RuntimeResources {
    fn drop(&mut self) {
        self.shutdown();
    }
}
