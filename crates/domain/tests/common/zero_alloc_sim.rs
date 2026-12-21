use domain::{
    AppConfig, AppState, CommandBuffer, ControllerSample, FrameInput, WallClockKey, WristToast,
};

use super::zero_alloc_base::run_base;
use super::zero_alloc_wrist::run_wrist_scenarios;

#[derive(Default, Debug)]
pub struct Fired {
    pub base: [usize; 16],
    pub detail_opened: usize,
    pub detail_auto_closed: usize,
    pub toast_shown: usize,
    pub toast_cleared: usize,
    pub cycle_theme: usize,
    pub reduce_transparency: usize,
    pub cycle_keyboard_size: usize,
    pub clock_minute: usize,
}

impl Fired {
    #[must_use]
    pub fn all_positive(&self) -> bool {
        self.base.iter().all(|&n| n > 0)
            && self.detail_opened > 0
            && self.detail_auto_closed > 0
            && self.toast_shown > 0
            && self.toast_cleared > 0
            && self.cycle_theme > 0
            && self.reduce_transparency > 0
            && self.cycle_keyboard_size > 0
            && self.clock_minute > 0
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn tick_at(
    state: &mut AppState,
    cfg: &AppConfig,
    cmds: &mut CommandBuffer,
    left: ControllerSample,
    right: ControllerSample,
    now_ms: &mut u64,
    clock: WallClockKey,
    incoming_toast: Option<WristToast>,
) {
    *now_ms += 11;
    let input = FrameInput {
        now_ms: *now_ms,
        dt_secs: 1.0 / 90.0,
        left,
        right,
        incoming_toast,
        ..Default::default()
    };
    state.tick_with_clock(&input, cfg, Some(clock), cmds);
}

pub fn run_simulation(
    cfg: &AppConfig,
    state: &mut AppState,
    cmds: &mut CommandBuffer,
    wrist_left: ControllerSample,
    wrist_world: glam::Affine3A,
) -> Fired {
    let mut fired = Fired::default();
    let mut now_ms = 0_u64;
    run_base(
        cfg,
        state,
        cmds,
        wrist_left,
        wrist_world,
        &mut now_ms,
        &mut fired,
    );
    run_wrist_scenarios(
        cfg,
        state,
        cmds,
        wrist_left,
        wrist_world,
        &mut now_ms,
        &mut fired,
    );
    assert_eq!(now_ms, 110_000);
    fired
}
