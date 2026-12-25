use domain::{
    AppCommand::{RedrawWristUi, SaveConfigAsync},
    AppConfig, AppState, CommandBuffer, ControllerSample, DeviceRole, WallClockKey,
    WristButtonAction, WristToast, WristView,
};

use super::aim_at_wrist_button;
use super::ray_missing_all;
use super::zero_alloc_sim::{Fired, tick_at};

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
    let mut detail_ray = aim_at_wrist_button(
        wrist_world,
        cfg,
        WristButtonAction::ToggleBatteryDetail,
        WristView::Home,
    );
    detail_ray.trigger_value = 0.9;
    tick_at(
        state, cfg, cmds, wrist_left, detail_ray, now_ms, clock0, None,
    );
    detail_ray.trigger_value = 0.0;
    tick_at(
        state, cfg, cmds, wrist_left, detail_ray, now_ms, clock0, None,
    );
    assert_eq!(state.wrist.view, WristView::BatteryDetail);
    let opened = state.wrist.detail_opened_at_ms.unwrap_or_default();
    assert_eq!(opened, *now_ms);
    fired.detail_opened += 1;
    for _ in 0..910 {
        let right = ray_missing_all();
        tick_at(state, cfg, cmds, wrist_left, right, now_ms, clock0, None);
        if *now_ms - opened < 10_000 {
            assert_eq!(state.wrist.view, WristView::BatteryDetail);
        } else {
            assert_eq!(state.wrist.view, WristView::Home);
            assert!(cmds.contains(&RedrawWristUi));
            fired.detail_auto_closed += 1;
        }
    }

    let toast = WristToast::low_battery(DeviceRole::Hmd, 15);
    let right = ray_missing_all();
    tick_at(
        state,
        cfg,
        cmds,
        wrist_left,
        right,
        now_ms,
        clock0,
        Some(toast),
    );
    assert_eq!(state.wrist.active_toast(), Some(toast));
    assert!(cmds.contains(&RedrawWristUi));
    fired.toast_shown += 1;
    let started = *now_ms;
    for _ in 0..546 {
        let right = ray_missing_all();
        tick_at(state, cfg, cmds, wrist_left, right, now_ms, clock0, None);
        if *now_ms - started < 6_000 {
            assert_eq!(state.wrist.active_toast(), Some(toast));
            assert!(!cmds.contains(&RedrawWristUi));
        } else {
            assert_eq!(state.wrist.active_toast(), None);
            assert_eq!(state.wrist.pending_toast, None);
            assert!(cmds.contains(&RedrawWristUi));
            fired.toast_cleared += 1;
        }
    }

    let pushed = WristToast::notice("pending toast");
    state.push_toast(pushed, *now_ms);
    assert_eq!(state.wrist.active_toast(), Some(pushed));
    fired.toast_shown += 1;
    let started2 = *now_ms;
    for k in 1..=546_u64 {
        let right = ray_missing_all();
        tick_at(state, cfg, cmds, wrist_left, right, now_ms, clock0, None);
        if *now_ms - started2 < 6_000 {
            assert_eq!(state.wrist.active_toast(), Some(pushed));
            assert_eq!(cmds.contains(&RedrawWristUi), k == 1);
        } else {
            assert_eq!(state.wrist.active_toast(), None);
            assert!(cmds.contains(&RedrawWristUi));
            fired.toast_cleared += 1;
        }
    }

    let clock1 = WallClockKey::new(1, 1, 0, 0, 1);
    let right = ray_missing_all();
    tick_at(state, cfg, cmds, wrist_left, right, now_ms, clock1, None);
    assert!(cmds.contains(&RedrawWristUi));
    assert_eq!(state.wrist.last_clock_key, Some(clock1));
    fired.clock_minute += 1;
    let right = ray_missing_all();
    tick_at(state, cfg, cmds, wrist_left, right, now_ms, clock1, None);
    assert!(!cmds.contains(&RedrawWristUi));

    // Language toggle from QuickSettings: press/release toggles config + saves.
    let wa = |action: WristButtonAction, view: WristView, value: f32| {
        let mut c = aim_at_wrist_button(wrist_world, cfg, action, view);
        c.trigger_value = value;
        c
    };
    for value in [0.9_f32, 0.0] {
        tick_at(
            state,
            cfg,
            cmds,
            wrist_left,
            wa(
                WristButtonAction::ToggleQuickSettings,
                WristView::Home,
                value,
            ),
            now_ms,
            clock1,
            None,
        );
    }
    assert_eq!(state.wrist.view, WristView::QuickSettings);
    let before = state.config.ui.language;
    tick_at(
        state,
        cfg,
        cmds,
        wrist_left,
        wa(
            WristButtonAction::ToggleLanguage,
            WristView::QuickSettings,
            0.9,
        ),
        now_ms,
        clock1,
        None,
    );
    assert_eq!(state.config.ui.language, before);
    tick_at(
        state,
        cfg,
        cmds,
        wrist_left,
        wa(
            WristButtonAction::ToggleLanguage,
            WristView::QuickSettings,
            0.0,
        ),
        now_ms,
        clock1,
        None,
    );
    assert_ne!(state.config.ui.language, before);
    assert!(cmds.contains(&SaveConfigAsync));
    assert!(cmds.contains(&RedrawWristUi));
    fired.toggle_language += 1;

    for _ in 0..2_989 {
        let right = ray_missing_all();
        tick_at(state, cfg, cmds, wrist_left, right, now_ms, clock1, None);
    }
}
