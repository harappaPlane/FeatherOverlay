use std::time::Instant;

use domain::{AppCommand, AppState, MAX_DESKTOP_WINDOWS, WallClockKey};
use platform_win::{
    CapturedTexture, MediaService, MonitorCaptureHub, MonitorSnapshot, NotificationService,
};
use vr_openvr::{OverlayManager, VrContext, VrInputAdapter};

use crate::config_watcher::ConfigWatcher;
use crate::perf_breakdown::{ExecCmdBucket, ExecTiming, classify_exec_cmd, elapsed_ns};

use super::CommandExecutor;
use super::dispatch::DispatchCtx;

impl CommandExecutor {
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
        now_ms: u64,
        vr_input: &VrInputAdapter,
        vr_ctx: &VrContext,
        media_service: &MediaService,
        notification_service: &NotificationService,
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
            now_ms,
            vr_input,
            vr_ctx,
            media_service,
            notification_service,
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
        now_ms: u64,
        vr_input: &VrInputAdapter,
        vr_ctx: &VrContext,
        media_service: &MediaService,
        notification_service: &NotificationService,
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
            now_ms,
            vr_input,
            vr_ctx,
            media_service,
            notification_service,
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
