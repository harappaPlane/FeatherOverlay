use domain::{
    AppCommand::{RedrawWristUi, SaveConfigAsync},
    AppConfig, AppState, CommandBuffer, ControllerSample, WallClockKey, WristButtonAction,
};

use super::aim_at_wrist_button;
use super::ray_missing_all;
use super::zero_alloc_satellites::run_battery_and_media;
use super::zero_alloc_sim::{Fired, tick_at};
use super::zero_alloc_toast::run_toast_lifecycle;

pub(super) struct TapRig {
    pub wrist_left: ControllerSample,
    pub wrist_world: glam::Affine3A,
    pub clock: WallClockKey,
}

pub(super) fn tap_at(
    state: &mut AppState,
    cfg: &AppConfig,
    cmds: &mut CommandBuffer,
    rig: &TapRig,
    action: WristButtonAction,
    now_ms: &mut u64,
) -> bool {
    let mut saves = false;
    for trig in [0.9_f32, 0.0] {
        let mut ray = aim_at_wrist_button(rig.wrist_world, cfg, action);
        ray.trigger_value = trig;
        tick_at(
            state,
            cfg,
            cmds,
            rig.wrist_left,
            ray,
            now_ms,
            rig.clock,
            None,
        );
        saves |= cmds.contains(&SaveConfigAsync);
    }
    saves
}

#[allow(clippy::too_many_arguments)]
pub(super) fn run_wrist_scenarios(
    cfg: &AppConfig,
    state: &mut AppState,
    cmds: &mut CommandBuffer,
    wrist_left: ControllerSample,
    wrist_world: glam::Affine3A,
    now_ms: &mut u64,
    fired: &mut Fired,
) {
    let clock0 = WallClockKey::new(1, 1, 0, 0, 0);
    let clock1 = WallClockKey::new(1, 1, 0, 0, 1);

    run_battery_and_media(
        cfg,
        state,
        cmds,
        wrist_left,
        wrist_world,
        now_ms,
        clock0,
        fired,
    );
    run_toast_lifecycle(cfg, state, cmds, wrist_left, now_ms, clock0, fired);

    // Wall-clock minute rollover redraws wrist UI once; same key stays quiet.
    tick_at(
        state,
        cfg,
        cmds,
        wrist_left,
        ray_missing_all(),
        now_ms,
        clock1,
        None,
    );
    assert!(cmds.contains(&RedrawWristUi));
    assert_eq!(state.wrist.last_clock_key, Some(clock1));
    fired.clock_minute += 1;
    tick_at(
        state,
        cfg,
        cmds,
        wrist_left,
        ray_missing_all(),
        now_ms,
        clock1,
        None,
    );
    assert!(!cmds.contains(&RedrawWristUi));
}
