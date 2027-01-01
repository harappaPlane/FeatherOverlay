mod dispatch;
mod execute;
mod haptics;
mod log_helpers;
mod satellites;
mod settings;

pub use haptics::haptic_pulse;
pub use settings::MAX_SETTINGS_SWATCHES;

use domain::{
    AppState, KeyboardLayoutKind, KeyboardSize, MAX_DESKTOP_WINDOWS, Rgba8, ThemePalette, WindowId,
};
use platform_win::{AsyncWinInputSender, D3dContext, PlatformResult};
use ui_renderer::DesktopBarRenderSnapshot;
use vr_openvr::OverlayManager;

use crate::ui_bridge::{ThemeSyncDiff, UiBridge};

pub use crate::ui_bridge::{subregion_byte_offset, subregion_row_pitch};

/// Concrete imperative-shell dispatcher translating [`AppCommand`](domain::AppCommand) slices
/// directly to `platform-win`, `vr-openvr`, `ui-renderer`, and `ConfigWatcher`.
pub struct CommandExecutor {
    input_sender: AsyncWinInputSender,
    ui_bridge: UiBridge,
}

impl CommandExecutor {
    /// Initializes UI renderers, theme state, laser color, and core D3D11 BGRA8 textures.
    pub fn new(
        d3d: &D3dContext,
        overlays: &OverlayManager,
        layout: KeyboardLayoutKind,
        size: KeyboardSize,
        initial_palette: ThemePalette,
        initial_generation: u64,
    ) -> PlatformResult<Self> {
        let mut ui_bridge =
            UiBridge::with_keyboard(initial_palette, initial_generation, layout, size);
        ui_bridge.init_textures(d3d, overlays)?;

        Ok(Self {
            input_sender: AsyncWinInputSender::new(),
            ui_bridge,
        })
    }

    /// Synchronizes theme state and reports which UI/laser subsystems changed.
    pub fn sync_theme_diff(&mut self, palette: ThemePalette, generation: u64) -> ThemeSyncDiff {
        self.ui_bridge.sync_theme_diff(palette, generation)
    }

    /// Synchronizes the active theme palette/generation and reports whether UI redraw is needed.
    pub fn sync_theme(&mut self, palette: ThemePalette, generation: u64) -> bool {
        self.ui_bridge.sync_theme(palette, generation)
    }

    /// Returns the currently active theme palette.
    #[must_use]
    pub const fn active_palette(&self) -> ThemePalette {
        self.ui_bridge.active_palette()
    }

    /// Updates laser beam and dot colors to match `color`. Returns `true` on success.
    pub fn set_laser_color(
        &mut self,
        d3d: &D3dContext,
        overlays: &OverlayManager,
        color: Rgba8,
    ) -> bool {
        self.ui_bridge.update_laser_color(d3d, overlays, color)
    }

    /// Returns `true` when laser textures are missing or the active laser color is not yet applied.
    #[must_use]
    pub fn laser_needs_retry(&self) -> bool {
        self.ui_bridge.laser_needs_retry()
    }

    /// Syncs cached visual modifier and OS lock state for the keyboard renderer.
    pub fn sync_keyboard_modifiers_for_state(&mut self, state: &AppState) {
        self.ui_bridge.sync_keyboard_modifiers(
            state.keyboard.is_shift_active(),
            state.keyboard.os_locks.caps_lock,
            state.keyboard.os_locks,
        );
    }

    /// Re-renders and uploads the virtual keyboard for the active theme palette.
    pub fn redraw_keyboard_for_theme(&mut self, d3d: &D3dContext, overlays: &OverlayManager) {
        self.ui_bridge
            .render_and_upload_keyboard_full(d3d, overlays);
    }

    /// Invalidates the settings panel renderer so the next redraw repaints fully.
    pub fn invalidate_settings(&mut self) {
        self.ui_bridge.invalidate_settings();
    }

    /// Returns `true` when the settings panel D3D11 texture is currently allocated.
    #[must_use]
    pub fn has_settings_texture(&self) -> bool {
        self.ui_bridge.has_settings_texture()
    }

    /// Returns `true` when the settings panel texture is missing or its upload failed.
    #[must_use]
    pub fn settings_needs_retry(&self) -> bool {
        self.ui_bridge.settings_needs_retry()
    }

    /// Re-renders and uploads desktop control bars for all currently active windows.
    pub fn redraw_all_desktop_bars(
        &mut self,
        d3d: &D3dContext,
        overlays: &OverlayManager,
        state: &mut AppState,
    ) {
        for wid in 0..MAX_DESKTOP_WINDOWS {
            let id = wid as WindowId;
            if let Some(snap) = DesktopBarRenderSnapshot::from_state(state, id) {
                self.ui_bridge
                    .render_and_upload_desktop_bar(id, d3d, overlays, &snap);
                if let Some(win) = state.window_mut(id) {
                    win.bar.dirty = false;
                }
            }
        }
    }

    /// Drops retired UI textures whose 3-frame deferred release window has elapsed.
    pub fn recycle_delayed_releases(&mut self, frame_index: u64) {
        self.ui_bridge.recycle_delayed_releases(frame_index);
    }

    /// Releases any held mouse buttons or keyboard scancodes immediately.
    pub fn release_all_inputs(&mut self) {
        if let Err(err) = self.input_sender.release_all_stuck_inputs() {
            log::error!("[input] release_all_stuck_inputs failed: {err}");
        }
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

    /// Recreates core UI D3D11 textures after a D3D11 device-lost recovery.
    pub fn rebuild_ui_textures(
        &mut self,
        d3d: &D3dContext,
        overlays: &OverlayManager,
    ) -> PlatformResult<()> {
        self.ui_bridge.rebuild_textures(d3d, overlays)
    }
}
