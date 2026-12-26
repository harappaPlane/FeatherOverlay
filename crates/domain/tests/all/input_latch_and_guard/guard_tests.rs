use crate::common::bar_sim::{bar_sample, click_bar, px_rect_center_uv, settings_button_uv};
use crate::common::hand_switch_support::{
    bar_dragging, bar_state, grabbing, no_wrist_cfg, setup, step, step_r, wrist_setup,
};
use crate::common::{aim_at_wrist_uv, ray_aimed_at_desktop as aim, tap_wrist_button};
use domain::DesktopBarAction::ToggleSettings as TS;
use domain::Hand::Right;
use domain::InteractionMode::{Grabbing, Idle};
use domain::OverlayId::{Desktop, Wrist};
use domain::WristButtonAction::{AdjustDiagonal, ToggleQuickSettings};
use domain::WristView::QuickSettings;
use domain::wrist::{hit_test_wrist, wrist_world_transform};
use domain::{
    AppCommand, AppConfig, AppState, CommandBuffer, OPACITY_SLIDER_HIT_PX, QUICK_SETTINGS_BUTTONS,
};
use glam::Vec2;

fn setup_busy_bar_press() -> (AppConfig, AppState, CommandBuffer) {
    let cfg = no_wrist_cfg();
    let (mut s, mut cmds) = setup(&cfg);
    let press = bar_sample(&s, 0, settings_button_uv(), 0.9);
    step_r(&mut s, &cfg, &mut cmds, 10, press);
    assert!(bar_state(&s, Right, Some(TS), Some(TS), false));
    (cfg, s, cmds)
}

#[test]
fn unsampled_release_exits_opacity_drag_safely() {
    let cfg = no_wrist_cfg();
    let (mut s, mut cmds) = setup(&cfg);
    let mut t = 100_u64;
    click_bar(&mut s, &cfg, 0, settings_button_uv(), &mut t, &mut cmds);
    assert!(s.is_settings_open(0));
    let drag = bar_sample(&s, 0, px_rect_center_uv(OPACITY_SLIDER_HIT_PX), 0.9);
    t += 11;
    step_r(&mut s, &cfg, &mut cmds, t, drag);
    assert!(bar_dragging(&s, Right));

    let mut stale = drag;
    stale.actions_sampled = false;
    stale.trigger_value = 0.9;
    t += 11;
    step_r(&mut s, &cfg, &mut cmds, t, stale);
    assert_eq!(s.mode, Idle);
    assert!(!bar_dragging(&s, Right));
}

#[test]
fn unsampled_release_exits_desktop_grab_safely() {
    let cfg = no_wrist_cfg();
    let (mut s, mut cmds) = setup(&cfg);
    let mut g = aim(&s, Vec2::new(0.5, 0.5));
    g.grab_pressed = true;
    step_r(&mut s, &cfg, &mut cmds, 10, g);
    assert!(grabbing(&s, Right, Desktop(0)));

    let mut stale = g;
    stale.actions_sampled = false;
    stale.grab_pressed = true;
    step_r(&mut s, &cfg, &mut cmds, 21, stale);
    assert_eq!(s.mode, Idle);
    for i in 0..3_u64 {
        step_r(&mut s, &cfg, &mut cmds, 32 + i * 11, stale);
        assert!(!matches!(s.mode, Grabbing { .. }));
    }
}

#[test]
fn unsampled_release_and_disable_exit_wrist_grab_with_save() {
    let (cfg, mut s, mut cmds, left) = wrist_setup();
    let world = wrist_world_transform(left.pose, &cfg.wrist);
    let mut g = aim_at_wrist_uv(world, &cfg, Vec2::new(0.5, 0.5));
    g.grab_pressed = true;
    step(&mut s, &cfg, &mut cmds, 111, left, g);
    assert!(grabbing(&s, Right, Wrist));

    let mut stale = g;
    stale.actions_sampled = false;
    stale.grab_pressed = true;
    step(&mut s, &cfg, &mut cmds, 122, left, stale);
    assert_eq!(s.mode, Idle);
    assert!(cmds.contains(&AppCommand::SaveConfigAsync));

    let mut rel = g;
    rel.grab_pressed = false;
    step(&mut s, &cfg, &mut cmds, 133, left, rel);
    step(&mut s, &cfg, &mut cmds, 144, left, g);
    assert!(grabbing(&s, Right, Wrist));

    let mut disabled = cfg;
    disabled.wrist.enabled = false;
    step(&mut s, &disabled, &mut cmds, 155, left, g);
    assert_eq!(s.mode, Idle);
    assert!(cmds.contains(&AppCommand::SaveConfigAsync));
}

#[test]
fn quick_settings_minus_button_returns_negative_action_and_decreases_diagonal() {
    let minus = QUICK_SETTINGS_BUTTONS
        .iter()
        .find(|b| b.action == AdjustDiagonal(-1))
        .expect("minus button");
    let minus_uv = Vec2::new(
        (minus.u_min + minus.u_max) * 0.5,
        (minus.v_min + minus.v_max) * 0.5,
    );
    let hit = hit_test_wrist(minus_uv, QuickSettings);
    assert_eq!(hit, Some(AdjustDiagonal(-1)));

    let (cfg, mut s, mut cmds, left) = wrist_setup();
    let mut t = 100_u64;
    tap_wrist_button(&mut s, &cfg, left, ToggleQuickSettings, &mut t, &mut cmds);
    assert_eq!(s.wrist.view, QuickSettings);
    let before = s.effective_config().display.diagonal_meters;
    let world = wrist_world_transform(left.pose, &cfg.wrist);
    let mut press = aim_at_wrist_uv(world, &cfg, minus_uv);
    for trig in [0.9_f32, 0.0] {
        press.trigger_value = trig;
        t += 20;
        step(&mut s, &cfg, &mut cmds, t, left, press);
    }
    let after = s.effective_config().display.diagonal_meters;
    assert!(after < before, "before={before} after={after}");
    assert!(cmds.contains(&AppCommand::SaveConfigAsync));
}

#[test]
fn busy_bar_press_blocks_left_grab_but_allows_active_right_grab() {
    let (cfg, mut s, mut cmds) = setup_busy_bar_press();
    let mut left = aim(&s, Vec2::new(0.3, 0.5));
    left.grab_pressed = true;
    let right_hold = bar_sample(&s, 0, settings_button_uv(), 0.9);
    step(&mut s, &cfg, &mut cmds, 21, left, right_hold);
    assert_eq!(s.active_hand, Right);
    assert!(bar_state(&s, Right, Some(TS), Some(TS), false));

    let (cfg, mut s, mut cmds) = setup_busy_bar_press();
    let mut right = aim(&s, Vec2::new(0.5, 0.5));
    (right.grab_pressed, right.trigger_value) = (true, 0.9);
    step_r(&mut s, &cfg, &mut cmds, 21, right);
    assert!(grabbing(&s, Right, Desktop(0)));
}
