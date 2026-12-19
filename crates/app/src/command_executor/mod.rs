mod dispatch;
mod textures;

use domain::{AppCommand, AppState, KeyboardLayoutKind};
use platform_win::{
    CapturedTexture, D3dContext, MonitorSnapshot, PlatformResult, WgcCapturer, WinInputSender,
};
use vr_openvr::{KeyboardRenderer, OverlayManager};
use windows::Win32::Graphics::Direct3D11::ID3D11Texture2D;

use crate::config_watcher::ConfigWatcher;
use crate::desktop_bar_ui::DesktopBarRenderer;
use crate::wrist_ui::WristUiRenderer;

use self::dispatch::DispatchCtx;
pub use self::textures::{subregion_byte_offset, subregion_row_pitch};

/// Concrete imperative-shell dispatcher translating [`AppCommand`] slices directly
/// to `platform-win`, `vr-openvr`, `WristUiRenderer`, and `ConfigWatcher`.
pub struct CommandExecutor {
    input_sender: WinInputSender,
    keyboard_renderer: KeyboardRenderer,
    wrist_renderer: WristUiRenderer,
    desktop_bar_renderer: DesktopBarRenderer,
    keyboard_texture: Option<ID3D11Texture2D>,
    wrist_texture: Option<ID3D11Texture2D>,
    desktop_bar_texture: Option<ID3D11Texture2D>,
    high_priority_active: bool,
}

impl CommandExecutor {
    /// Initializes UI renderers and allocates initial D3D11 BGRA8 textures.
    pub fn new(
        d3d: &D3dContext,
        overlays: &OverlayManager,
        layout: KeyboardLayoutKind,
    ) -> PlatformResult<Self> {
        let keyboard_renderer = KeyboardRenderer::new(layout);
        let wrist_renderer = WristUiRenderer::new();
        let desktop_bar_renderer = DesktopBarRenderer::new();
        let (keyboard_texture, wrist_texture, desktop_bar_texture) = textures::create_ui_textures(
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
            keyboard_texture: Some(keyboard_texture),
            wrist_texture: Some(wrist_texture),
            desktop_bar_texture: Some(desktop_bar_texture),
            high_priority_active: false,
        })
    }

    /// Returns whether the high-priority OpenVR action set is currently active.
    #[must_use]
    pub const fn is_high_priority_active(&self) -> bool {
        self.high_priority_active
    }

    /// Releases any held mouse buttons or keyboard scancodes immediately.
    pub fn release_all_inputs(&mut self) {
        let _ = self.input_sender.release_all_stuck_inputs();
    }

    /// Releases keyboard, wrist, and desktop bar D3D11 textures (must run before recreating the D3D11 device).
    pub fn release_ui_textures(&mut self) {
        self.keyboard_texture = None;
        self.wrist_texture = None;
        self.desktop_bar_texture = None;
    }

    /// Returns `true` when UI D3D11 textures were released and need rebuilding on the current device.
    #[must_use]
    pub const fn needs_ui_texture_rebuild(&self) -> bool {
        self.keyboard_texture.is_none()
            || self.wrist_texture.is_none()
            || self.desktop_bar_texture.is_none()
    }

    /// Recreates keyboard, wrist, and desktop bar D3D11 textures after a D3D11 device-lost recovery.
    pub fn rebuild_ui_textures(
        &mut self,
        d3d: &D3dContext,
        overlays: &OverlayManager,
    ) -> PlatformResult<()> {
        let (kb_tex, wrist_tex, bar_tex) = textures::create_ui_textures(
            d3d,
            overlays,
            &self.keyboard_renderer,
            &self.wrist_renderer,
            &self.desktop_bar_renderer,
        )?;
        self.keyboard_texture = Some(kb_tex);
        self.wrist_texture = Some(wrist_tex);
        self.desktop_bar_texture = Some(bar_tex);
        Ok(())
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
    ) {
        let mut ctx = DispatchCtx {
            state,
            capturer,
            overlays,
            monitors,
            config_watcher,
            last_desktop_tex,
            clock_hms,
        };
        for &cmd in commands {
            self.dispatch_one(cmd, &mut ctx);
        }
        let _ = self.input_sender.flush_batch();
    }
}
