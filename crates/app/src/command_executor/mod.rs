mod dispatch;

use domain::{AppCommand, AppState, KeyboardLayoutKind, KeyboardSize, ThemePalette, WallClockKey};
use platform_win::{
    CapturedTexture, D3dContext, MonitorSnapshot, PlatformResult, WgcCapturer, WinInputSender,
};
use vr_openvr::{OverlayManager, VrContext, VrInputAdapter};

use crate::config_watcher::ConfigWatcher;
use crate::desktop_bar_ui::DesktopBarRenderer;
use crate::ui_bridge::UiBridge;

use self::dispatch::DispatchCtx;
pub use crate::ui_bridge::{subregion_byte_offset, subregion_row_pitch};

/// Concrete imperative-shell dispatcher translating [`AppCommand`] slices directly
/// to `platform-win`, `vr-openvr`, `ui-renderer`, and `ConfigWatcher`.
pub struct CommandExecutor {
    input_sender: WinInputSender,
    desktop_bar_renderer: DesktopBarRenderer,
    ui_bridge: UiBridge,
}

impl CommandExecutor {
    /// Initializes UI renderers, theme state, and initial D3D11 BGRA8 textures.
    pub fn new(
        d3d: &D3dContext,
        overlays: &OverlayManager,
        layout: KeyboardLayoutKind,
        size: KeyboardSize,
        initial_palette: ThemePalette,
        initial_generation: u64,
    ) -> PlatformResult<Self> {
        let desktop_bar_renderer = DesktopBarRenderer::new();
        let mut ui_bridge =
            UiBridge::with_keyboard(initial_palette, initial_generation, layout, size);
        ui_bridge.init_textures(d3d, overlays, &desktop_bar_renderer)?;

        Ok(Self {
            input_sender: WinInputSender::new(),
            desktop_bar_renderer,
            ui_bridge,
        })
    }

    /// Synchronizes the active theme palette/generation and reports whether UI redraw is needed.
    pub fn sync_theme(&mut self, palette: ThemePalette, generation: u64) -> bool {
        self.ui_bridge.sync_theme(palette, generation)
    }

    /// Re-renders and uploads the virtual keyboard for the active theme palette.
    pub fn redraw_keyboard_for_theme(&mut self, d3d: &D3dContext, overlays: &OverlayManager) {
        self.ui_bridge
            .render_and_upload_keyboard_full(d3d, overlays);
    }

    /// Drops retired keyboard textures whose 3-frame deferred release window has elapsed.
    pub fn recycle_delayed_releases(&mut self, frame_index: u64) {
        let _ = self.ui_bridge.recycle_delayed_releases(frame_index);
    }

    /// Releases any held mouse buttons or keyboard scancodes immediately.
    pub fn release_all_inputs(&mut self) {
        let _ = self.input_sender.release_all_stuck_inputs();
    }

    /// Releases keyboard, wrist, and desktop bar D3D11 textures (must run before recreating the D3D11 device).
    pub fn release_ui_textures(&mut self) {
        self.ui_bridge.release_textures();
    }

    /// Returns `true` when UI D3D11 textures were released and need rebuilding on the current device.
    #[must_use]
    pub fn needs_ui_texture_rebuild(&self) -> bool {
        self.ui_bridge.needs_rebuild()
    }

    /// Recreates keyboard, wrist, and desktop bar D3D11 textures after a D3D11 device-lost recovery.
    pub fn rebuild_ui_textures(
        &mut self,
        d3d: &D3dContext,
        overlays: &OverlayManager,
    ) -> PlatformResult<()> {
        self.ui_bridge
            .rebuild_textures(d3d, overlays, &self.desktop_bar_renderer)
    }

    /// Dispatches all commands emitted by a single `AppState::tick`, batching
    /// Win32 mouse/keyboard inputs into one atomic `SendInput` call at tick end.
    #[allow(clippy::too_many_arguments)]
    pub fn execute(
        &mut self,
        commands: &[AppCommand],
        state: &AppState,
        capturer: &mut WgcCapturer,
        overlays: &OverlayManager,
        monitors: &MonitorSnapshot,
        config_watcher: &ConfigWatcher,
        last_desktop_tex: &mut Option<CapturedTexture>,
        clock_key: WallClockKey,
        frame_index: u64,
        vr_input: &VrInputAdapter,
        vr_ctx: &VrContext,
    ) {
        let mut ctx = DispatchCtx {
            state,
            capturer,
            overlays,
            monitors,
            config_watcher,
            last_desktop_tex,
            clock_key,
            frame_index,
            vr_input,
            vr_ctx,
        };
        for &cmd in commands {
            self.dispatch_one(cmd, &mut ctx);
        }
        let _ = self.input_sender.flush_batch();
    }
}
