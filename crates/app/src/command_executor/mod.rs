mod dispatch;

use domain::{AppCommand, AppState, KeyboardLayoutKind, ThemePalette};
use platform_win::{
    CapturedTexture, D3dContext, MonitorSnapshot, PlatformResult, WgcCapturer, WinInputSender,
};
use vr_openvr::{KeyboardRenderer, OverlayManager, VrContext, VrInputAdapter};

use crate::config_watcher::ConfigWatcher;
use crate::desktop_bar_ui::DesktopBarRenderer;
use crate::ui_bridge::UiBridge;
use crate::wrist_ui::WristUiRenderer;

use self::dispatch::DispatchCtx;
pub use crate::ui_bridge::{subregion_byte_offset, subregion_row_pitch};

/// Concrete imperative-shell dispatcher translating [`AppCommand`] slices directly
/// to `platform-win`, `vr-openvr`, `WristUiRenderer`, and `ConfigWatcher`.
pub struct CommandExecutor {
    input_sender: WinInputSender,
    keyboard_renderer: KeyboardRenderer,
    wrist_renderer: WristUiRenderer,
    desktop_bar_renderer: DesktopBarRenderer,
    ui_bridge: UiBridge,
}

impl CommandExecutor {
    /// Initializes UI renderers, theme state, and initial D3D11 BGRA8 textures.
    pub fn new(
        d3d: &D3dContext,
        overlays: &OverlayManager,
        layout: KeyboardLayoutKind,
        initial_palette: ThemePalette,
        initial_generation: u64,
    ) -> PlatformResult<Self> {
        let keyboard_renderer = KeyboardRenderer::new(layout);
        let wrist_renderer = WristUiRenderer::new();
        let desktop_bar_renderer = DesktopBarRenderer::new();
        let mut ui_bridge = UiBridge::new(initial_palette, initial_generation);
        ui_bridge.init_legacy_textures(
            d3d,
            overlays,
            &keyboard_renderer,
            &wrist_renderer,
            &desktop_bar_renderer,
        )?;

        Ok(Self {
            input_sender: WinInputSender::new(),
            keyboard_renderer,
            wrist_renderer,
            desktop_bar_renderer,
            ui_bridge,
        })
    }

    /// Synchronizes the active theme palette/generation and reports whether UI redraw is needed.
    pub fn sync_theme(&mut self, palette: ThemePalette, generation: u64) -> bool {
        self.ui_bridge.sync_theme(palette, generation)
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
        self.ui_bridge.rebuild_legacy_textures(
            d3d,
            overlays,
            &self.keyboard_renderer,
            &self.wrist_renderer,
            &self.desktop_bar_renderer,
        )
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
        clock_hms: (u8, u8, u8),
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
            clock_hms,
            vr_input,
            vr_ctx,
        };
        for &cmd in commands {
            self.dispatch_one(cmd, &mut ctx);
        }
        let _ = self.input_sender.flush_batch();
    }
}
