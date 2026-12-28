mod dispatch;
mod log_helpers;
mod satellites;

use std::time::Instant;

use domain::{
    AppCommand, AppState, KeyboardLayoutKind, KeyboardSize, MAX_DESKTOP_WINDOWS, Rgba8,
    ThemePalette, WallClockKey, WindowId,
};
use platform_win::{
    AsyncWinInputSender, CapturedTexture, D3dContext, MediaService, MonitorCaptureHub,
    MonitorSnapshot, PlatformResult,
};
use ui_renderer::DesktopBarRenderSnapshot;
use vr_openvr::{OverlayManager, VrContext, VrInputAdapter};

use crate::config_watcher::ConfigWatcher;
use crate::perf_breakdown::{ExecCmdBucket, ExecTiming, classify_exec_cmd, elapsed_ns};
use crate::ui_bridge::UiBridge;

use self::dispatch::DispatchCtx;
pub use crate::ui_bridge::{subregion_byte_offset, subregion_row_pitch};

/// Concrete imperative-shell dispatcher translating [`AppCommand`] slices directly
/// to `platform-win`, `vr-openvr`, `ui-renderer`, and `ConfigWatcher`.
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
        if let Err(err) = overlays.set_laser_color(initial_palette.laser) {
            log::warn!("[overlay] initial set_laser_color failed: {err}");
        }

        Ok(Self {
            input_sender: AsyncWinInputSender::new(),
            ui_bridge,
        })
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

    /// Updates laser beam and dot colors to match `color`.
    pub fn set_laser_color(&self, overlays: &OverlayManager, color: Rgba8) {
        if let Err(err) = overlays.set_laser_color(color) {
            log::warn!("[overlay] set_laser_color failed: {err}");
        }
    }

    /// Re-renders and uploads the virtual keyboard for the active theme palette.
    pub fn redraw_keyboard_for_theme(&mut self, d3d: &D3dContext, overlays: &OverlayManager) {
        self.ui_bridge
            .render_and_upload_keyboard_full(d3d, overlays);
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

    /// Dispatches all commands emitted by a single `AppState::tick`, batching
    /// Win32 mouse/keyboard inputs into one atomic `SendInput` call at tick end.
    #[allow(clippy::too_many_arguments)]
    pub fn execute(
        &mut self,
        commands: &[AppCommand],
        state: &AppState,
        capture_hub: &mut MonitorCaptureHub,
        overlays: &OverlayManager,
        monitors: &MonitorSnapshot,
        config_watcher: &ConfigWatcher,
        last_desktop_texs: &mut [Option<CapturedTexture>; MAX_DESKTOP_WINDOWS],
        clock_key: WallClockKey,
        frame_index: u64,
        vr_input: &VrInputAdapter,
        vr_ctx: &VrContext,
        media_service: &MediaService,
    ) {
        let _ = self.execute_timed(
            commands,
            state,
            capture_hub,
            overlays,
            monitors,
            config_watcher,
            last_desktop_texs,
            clock_key,
            frame_index,
            vr_input,
            vr_ctx,
            media_service,
            false,
        );
    }

    /// Dispatches all commands like [`Self::execute`], collecting per-bucket timings when
    /// `measure` is `true` and performing zero clock queries when `false`.
    #[allow(clippy::too_many_arguments)]
    pub fn execute_timed(
        &mut self,
        commands: &[AppCommand],
        state: &AppState,
        capture_hub: &mut MonitorCaptureHub,
        overlays: &OverlayManager,
        monitors: &MonitorSnapshot,
        config_watcher: &ConfigWatcher,
        last_desktop_texs: &mut [Option<CapturedTexture>; MAX_DESKTOP_WINDOWS],
        clock_key: WallClockKey,
        frame_index: u64,
        vr_input: &VrInputAdapter,
        vr_ctx: &VrContext,
        media_service: &MediaService,
        measure: bool,
    ) -> ExecTiming {
        let mut ctx = DispatchCtx {
            state,
            capture_hub,
            overlays,
            monitors,
            config_watcher,
            last_desktop_texs,
            clock_key,
            frame_index,
            vr_input,
            vr_ctx,
            media_service,
        };
        self.ui_bridge.begin_upload_batch();
        if !measure {
            for &cmd in commands {
                self.dispatch_one(cmd, &mut ctx);
            }
            let _ = self
                .ui_bridge
                .finish_upload_batch(ctx.capture_hub.d3d(), ctx.overlays);
            if let Err(err) = self.input_sender.flush_batch() {
                log::error!("[input] flush_batch failed: {err}");
            }
            return ExecTiming::default();
        }
        let mut timing = ExecTiming::default();
        for &cmd in commands {
            let t0 = Instant::now();
            self.dispatch_one(cmd, &mut ctx);
            let ns = elapsed_ns(t0);
            match classify_exec_cmd(&cmd) {
                ExecCmdBucket::Laser => timing.laser_ns = timing.laser_ns.saturating_add(ns),
                ExecCmdBucket::Ui => {
                    timing.ui_ns = timing.ui_ns.saturating_add(ns);
                    timing.ui_redraws = timing.ui_redraws.saturating_add(1);
                }
                ExecCmdBucket::Attach => timing.attach_ns = timing.attach_ns.saturating_add(ns),
                ExecCmdBucket::Haptic => timing.haptic_ns = timing.haptic_ns.saturating_add(ns),
                ExecCmdBucket::Input => timing.input_ns = timing.input_ns.saturating_add(ns),
                ExecCmdBucket::Other => timing.other_ns = timing.other_ns.saturating_add(ns),
            }
        }
        let t_ui = Instant::now();
        let _ = self
            .ui_bridge
            .finish_upload_batch(ctx.capture_hub.d3d(), ctx.overlays);
        timing.ui_ns = timing.ui_ns.saturating_add(elapsed_ns(t_ui));
        let t_flush = Instant::now();
        if let Err(err) = self.input_sender.flush_batch() {
            log::error!("[input] flush_batch failed: {err}");
        }
        timing.input_ns = timing.input_ns.saturating_add(elapsed_ns(t_flush));
        timing
    }
}
