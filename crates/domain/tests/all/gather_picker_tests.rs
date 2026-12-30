use crate::common;

use common::bar_sim::{bar_button_uv_for, click_bar};
use common::{
    dual_monitors, frame, ray_missing_all, tap_wrist_button, wrist_cfg_zero_offset, wrist_frame,
    wrist_left_facing_hmd,
};
use domain::{
    AppConfig, AppState, ControllerSample, DesktopBarAction, DesktopBarPopover, InteractionMode,
    OverlayId, WindowId, WristButtonAction, new_command_buffer,
};
use glam::{Affine3A, Vec2, Vec3};

fn aim_win(state: &AppState, wid: WindowId, uv: Vec2) -> ControllerSample {
    let win = state.window(wid).expect("window");
    let local = Vec3::new((uv.x - 0.5) * win.size.0, (0.5 - uv.y) * win.size.1, 1.0);
    ControllerSample {
        valid: true,
        pose: Affine3A::from_translation(win.pose.transform_point3(local)),
        ..Default::default()
    }
}

fn setup_n(
    n: usize,
) -> (
    AppConfig,
    AppState,
    domain::CommandBuffer,
    ControllerSample,
    u64,
) {
    let cfg = wrist_cfg_zero_offset();
    let mut state = AppState::new(cfg, dual_monitors());
    let mut cmds = new_command_buffer();
    let left = wrist_left_facing_hmd();
    let mut t = 100_u64;
    state.tick(&wrist_frame(t, left, ray_missing_all()), &cfg, &mut cmds);
    for _ in 0..n {
        tap_wrist_button(
            &mut state,
            &cfg,
            left,
            WristButtonAction::AddWindow,
            &mut t,
            &mut cmds,
        );
    }
    (cfg, state, cmds, left, t)
}

#[test]
fn gather_picker_noop_for_zero_unlocked_and_normal_reset_for_one_unlocked() {
    let (cfg, mut state, mut cmds, left, mut t) = setup_n(0);
    tap_wrist_button(
        &mut state,
        &cfg,
        left,
        WristButtonAction::ResetPose,
        &mut t,
        &mut cmds,
    );
    assert!(!state.gather_active);

    let (cfg, mut state, mut cmds, left, mut t) = setup_n(2);
    let locked_orig = Affine3A::from_translation(Vec3::new(-2.0, 0.5, -1.5));
    let unlocked_orig = Affine3A::from_translation(Vec3::new(2.0, 0.5, -1.5));
    state.windows[0].as_mut().unwrap().pose = locked_orig;
    state.windows[1].as_mut().unwrap().pose = unlocked_orig;
    let lock_uv = bar_button_uv_for(DesktopBarAction::ToggleLock, 2);
    click_bar(&mut state, &cfg, 0, lock_uv, &mut t, &mut cmds);
    assert!(state.is_window_locked(0));

    tap_wrist_button(
        &mut state,
        &cfg,
        left,
        WristButtonAction::ResetPose,
        &mut t,
        &mut cmds,
    );
    assert!(!state.gather_active);
    assert_eq!(state.window(0).unwrap().pose, locked_orig);
    assert_ne!(state.window(1).unwrap().pose, unlocked_orig);
    assert!(state.window(0).unwrap().pre_gather_pose.is_none());
    assert!(state.window(1).unwrap().pre_gather_pose.is_none());
}

#[test]
fn gather_picker_two_col_grid_closes_ui_pins_locked_and_cancel_restores_all() {
    let (cfg, mut state, mut cmds, left, mut t) = setup_n(3);
    let p0 = Affine3A::from_translation(Vec3::new(-2.5, 0.2, -2.0));
    let p1 = Affine3A::from_translation(Vec3::new(2.5, 0.2, -2.0));
    let p2 = Affine3A::from_translation(Vec3::new(0.0, 1.8, -2.5));
    state.windows[0].as_mut().unwrap().pose = p0;
    state.windows[1].as_mut().unwrap().pose = p1;
    state.windows[2].as_mut().unwrap().pose = p2;
    let lock_uv = bar_button_uv_for(DesktopBarAction::ToggleLock, 2);
    let settings_uv = bar_button_uv_for(DesktopBarAction::ToggleSettings, 2);
    click_bar(&mut state, &cfg, 0, lock_uv, &mut t, &mut cmds);
    click_bar(&mut state, &cfg, 1, settings_uv, &mut t, &mut cmds);
    assert_eq!(state.popover, DesktopBarPopover::WindowSettings(1));

    tap_wrist_button(
        &mut state,
        &cfg,
        left,
        WristButtonAction::ResetPose,
        &mut t,
        &mut cmds,
    );
    assert!(state.gather_active && !state.keyboard_visible);
    assert_eq!(state.popover, DesktopBarPopover::None);
    assert_eq!(state.window(0).unwrap().pose, p0);
    assert!(state.window(0).unwrap().pre_gather_pose.is_none());
    assert_eq!(state.window(1).unwrap().pre_gather_pose, Some(p1));
    assert_eq!(state.window(2).unwrap().pre_gather_pose, Some(p2));

    let (g1, g2) = (state.window(1).unwrap().pose, state.window(2).unwrap().pose);
    assert_ne!(g1, p1);
    assert_ne!(g2, p2);
    assert!((g1.translation - g2.translation).length() > 0.3);

    tap_wrist_button(
        &mut state,
        &cfg,
        left,
        WristButtonAction::ResetPose,
        &mut t,
        &mut cmds,
    );
    assert!(!state.gather_active);
    assert_eq!(state.window(0).unwrap().pose, p0);
    assert_eq!(state.window(1).unwrap().pose, p1);
    assert_eq!(state.window(2).unwrap().pose, p2);
    assert!(state.window(1).unwrap().pre_gather_pose.is_none());
    assert!(state.window(2).unwrap().pre_gather_pose.is_none());
}

#[test]
fn gather_picker_click_confirms_one_and_grab_continues_grabbing_while_others_restore() {
    let (cfg, mut state, mut cmds, left, mut t) = setup_n(2);
    let orig0 = Affine3A::from_translation(Vec3::new(-2.0, 0.0, -2.0));
    let orig1 = Affine3A::from_translation(Vec3::new(2.0, 0.0, -2.0));
    state.windows[0].as_mut().unwrap().pose = orig0;
    state.windows[1].as_mut().unwrap().pose = orig1;
    tap_wrist_button(
        &mut state,
        &cfg,
        left,
        WristButtonAction::ToggleKeyboard,
        &mut t,
        &mut cmds,
    );
    assert!(state.keyboard_visible);
    tap_wrist_button(
        &mut state,
        &cfg,
        left,
        WristButtonAction::ResetPose,
        &mut t,
        &mut cmds,
    );
    assert!(state.gather_active && !state.keyboard_visible);
    let gathered0 = state.window(0).unwrap().pose;

    let mut click0 = aim_win(&state, 0, Vec2::new(0.5, 0.5));
    click0.trigger_value = 0.9;
    t += 11;
    state.tick(&frame(t, click0), &cfg, &mut cmds);
    assert!(!state.gather_active);
    assert_eq!(state.window(0).unwrap().pose, gathered0);
    assert_eq!(state.window(1).unwrap().pose, orig1);

    click0.trigger_value = 0.0;
    t += 11;
    state.tick(&frame(t, click0), &cfg, &mut cmds);
    state.windows[0].as_mut().unwrap().pose = orig0;
    state.windows[1].as_mut().unwrap().pose = orig1;
    tap_wrist_button(
        &mut state,
        &cfg,
        left,
        WristButtonAction::ResetPose,
        &mut t,
        &mut cmds,
    );
    assert!(state.gather_active);

    let mut grab1 = aim_win(&state, 1, Vec2::new(0.5, 0.5));
    grab1.grab_pressed = true;
    t += 11;
    state.tick(&frame(t, grab1), &cfg, &mut cmds);
    assert!(!state.gather_active);
    assert_eq!(state.window(0).unwrap().pose, orig0);
    assert!(matches!(
        state.mode,
        InteractionMode::Grabbing {
            target: OverlayId::Desktop(1),
            ..
        }
    ));
}
