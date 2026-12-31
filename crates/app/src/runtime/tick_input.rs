use std::time::Instant;

use domain::{
    AppConfig, AppState, CommandBuffer, DeviceBattery, MAX_TRACKED_DEVICES, WallClockKey,
};

use crate::perf_breakdown::elapsed_ns;

use super::args::current_wall_clock;
use super::session::RuntimeResources;
use super::toast_queue::{
    PendingOsRemovalQueue, PendingToastQueue, tick_with_polled_input_and_removals,
};

/// Per-frame polled inputs assembled by the runtime loop before the domain tick.
pub(super) struct FramePollInput {
    pub now_ms: u64,
    pub dt_secs: f32,
    pub batteries: [DeviceBattery; MAX_TRACKED_DEVICES],
}

impl FramePollInput {
    pub(super) const fn new(
        now_ms: u64,
        dt_secs: f32,
        batteries: [DeviceBattery; MAX_TRACKED_DEVICES],
    ) -> Self {
        Self {
            now_ms,
            dt_secs,
            batteries,
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn poll_input_and_tick(
    res: &mut RuntimeResources,
    state: &mut AppState,
    cfg: &AppConfig,
    poll: FramePollInput,
    pending_toasts: &mut PendingToastQueue,
    pending_os_removals: &mut PendingOsRemovalQueue,
    input_err_streak: &mut u64,
    cmd_buffer: &mut CommandBuffer,
    measure: bool,
) -> (Option<WallClockKey>, u64, u64) {
    let scope = vr_openvr::PollInputScope {
        active_hand: state.high_priority_hand(),
        high_priority_hands: state.high_priority_hands(),
        scroll_hand: state.scroll_action_hand(),
        grab_depth_hand: state.grab_depth_hand(),
        block_vr_input: cfg.input.block_vr_input,
    };
    let t_input = measure.then(Instant::now);
    let media_state = res.media_service.poll_tick_state();
    let kb_locks = platform_win::poll_keyboard_lock_states();
    let polled = res
        .vr_input
        .poll_frame_input(
            &res.vr_ctx,
            poll.now_ms,
            poll.dt_secs,
            scope,
            poll.batteries,
        )
        .map(|mut f| {
            f.keyboard_locks = kb_locks;
            f
        });
    let vr_input_ns = t_input.map_or(0, elapsed_ns);
    let t_domain = measure.then(Instant::now);
    let result = tick_with_polled_input_and_removals(
        state,
        cfg,
        polled,
        media_state,
        pending_toasts,
        pending_os_removals,
        current_wall_clock,
        cmd_buffer,
    );
    let domain_ns = t_domain.map_or(0, elapsed_ns);
    match result {
        Ok(clock_key) => {
            *input_err_streak = 0;
            (Some(clock_key), vr_input_ns, domain_ns)
        }
        Err(err) => {
            *input_err_streak = input_err_streak.saturating_add(1);
            if *input_err_streak == 1 || input_err_streak.is_multiple_of(90) {
                log::warn!("[input] poll_frame_input failed: {err}");
            }
            (None, vr_input_ns, domain_ns)
        }
    }
}
