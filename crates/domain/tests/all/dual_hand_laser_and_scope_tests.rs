use crate::common;

use common::bar_sim::{aim_at_bar_uv, lock_button_uv};
use common::{
    aim_at_keyboard_key, aim_at_wrist_button, ray_aimed_at_desktop, ray_missing_all,
    single_monitor, wrist_cfg_zero_offset, wrist_frame, wrist_left_facing_hmd,
};
use domain::wrist::wrist_world_transform;
use domain::{
    AppCommand, AppConfig, AppState, ControllerSample, Hand, KeyboardLayoutKind, LaserVisual,
    WristButtonAction, WristView, new_command_buffer,
};
use glam::Vec2;

fn no_wrist_cfg() -> AppConfig {
    let mut cfg = AppConfig::default();
    cfg.input.pointer_smoothing = 0.0;
    cfg.wrist.enabled = false;
    cfg
}

fn laser_updates(cmds: &[AppCommand], hand: Hand) -> Vec<LaserVisual> {
    cmds.iter()
        .filter_map(|c| match c {
            AppCommand::UpdateLaser { hand: h, visual } if *h == hand => Some(*visual),
            _ => None,
        })
        .collect()
}

fn track_lasers(cmds: &[AppCommand], vis: &mut [bool; 2]) {
    for c in cmds {
        if let AppCommand::UpdateLaser { hand, visual } = c {
            vis[*hand as usize] = visual.visible;
        }
    }
}

fn setup_with_keyboard(cfg: &AppConfig) -> (AppState, domain::CommandBuffer, u64) {
    let mut state = AppState::new(*cfg, single_monitor());
    let mut cmds = new_command_buffer();
    common::ensure_window_zero(&mut state, &mut cmds);
    let mut show = ray_missing_all();
    show.toggle_keyboard = true;
    state.tick(&wrist_frame(10, ray_missing_all(), show), cfg, &mut cmds);
    assert!(state.keyboard_visible);
    state.tick(
        &wrist_frame(21, ray_missing_all(), ray_missing_all()),
        cfg,
        &mut cmds,
    );
    (state, cmds, 32)
}

#[test]
fn dual_lasers_show_and_hide_independently_across_desktop_bar_and_keyboard() {
    let cfg = no_wrist_cfg();
    let (mut state, mut cmds, mut t) = setup_with_keyboard(&cfg);
    let mut vis = [false, false];

    // Right hits Desktop, Left misses -> only Right laser visible and high-priority.
    let right_dt = ray_aimed_at_desktop(&state, Vec2::new(0.5, 0.5));
    state.tick(
        &wrist_frame(t, ray_missing_all(), right_dt),
        &cfg,
        &mut cmds,
    );
    track_lasers(&cmds, &mut vis);
    assert_eq!(vis, [false, true]);
    assert_eq!(state.high_priority_hands(), [false, true]);

    // Left enters Keyboard while Right stays on Desktop -> BOTH lasers visible and high-priority.
    let left_kb = aim_at_keyboard_key(&state, KeyboardLayoutKind::Jis, "a");
    t += 11;
    state.tick(&wrist_frame(t, left_kb, right_dt), &cfg, &mut cmds);
    track_lasers(&cmds, &mut vis);
    assert_eq!(vis, [true, true]);
    assert_eq!(state.high_priority_hands(), [true, true]);
    assert!(laser_updates(&cmds, Hand::Left).iter().any(|v| v.visible));
    assert!(laser_updates(&cmds, Hand::Right).iter().any(|v| v.visible));

    // Right drops to empty space -> Right hides, Left stays visible.
    t += 11;
    state.tick(&wrist_frame(t, left_kb, ray_missing_all()), &cfg, &mut cmds);
    track_lasers(&cmds, &mut vis);
    assert_eq!(vis, [true, false]);
    assert_eq!(state.high_priority_hands(), [true, false]);
    assert!(laser_updates(&cmds, Hand::Right).iter().any(|v| !v.visible));

    // Right aims at DesktopBar while Left aims at Desktop -> BOTH lasers visible.
    let right_bar = aim_at_bar_uv(&state, 0, lock_button_uv());
    let left_dt = ray_aimed_at_desktop(&state, Vec2::new(0.3, 0.5));
    t += 11;
    state.tick(&wrist_frame(t, left_dt, right_bar), &cfg, &mut cmds);
    track_lasers(&cmds, &mut vis);
    assert_eq!(vis, [true, true]);
    assert_eq!(state.high_priority_hands(), [true, true]);

    // Non-active hand (Left) hovering Desktop must NOT emit MoveMouseAbs.
    assert_eq!(state.active_hand, Hand::Right);
    let left_dt_moved = ray_aimed_at_desktop(&state, Vec2::new(0.7, 0.4));
    t += 11;
    state.tick(
        &wrist_frame(t, left_dt_moved, ray_missing_all()),
        &cfg,
        &mut cmds,
    );
    track_lasers(&cmds, &mut vis);
    assert_eq!(vis, [true, false]);
    assert_eq!(state.high_priority_hands(), [true, false]);
    assert!(
        !cmds
            .iter()
            .any(|c| matches!(c, AppCommand::MoveMouseAbs { .. })),
        "non-active hand hover on desktop must not move OS cursor"
    );

    // Hiding the entire overlay hides both lasers and clears high_priority_hands.
    let mut hide = ray_missing_all();
    hide.toggle_overlay = true;
    t += 11;
    state.tick(&wrist_frame(t, left_dt_moved, hide), &cfg, &mut cmds);
    track_lasers(&cmds, &mut vis);
    assert_eq!(vis, [false, false]);
    assert_eq!(state.high_priority_hands(), [false, false]);
}

#[test]
fn dual_lasers_work_with_wrist_and_both_hands_on_desktop_only_active_drives_cursor() {
    let cfg = wrist_cfg_zero_offset();
    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
    common::ensure_window_zero(&mut state, &mut cmds);
    let mut vis = [false, false];

    // Right hits wrist watch while desktop is hidden; Left holds wrist and hits no overlay.
    let left_holder = wrist_left_facing_hmd();
    let world = wrist_world_transform(left_holder.pose, &cfg.wrist);
    state.desktop_visible = false;
    let right_wrist = aim_at_wrist_button(
        world,
        &cfg,
        WristButtonAction::ToggleQuickSettings,
        WristView::Home,
    );
    state.tick(&wrist_frame(10, left_holder, right_wrist), &cfg, &mut cmds);
    track_lasers(&cmds, &mut vis);
    assert_eq!(vis, [false, true]);
    assert_eq!(state.high_priority_hands(), [false, true]);
    state.desktop_visible = true;

    // Both hands aim at Desktop: Right is active, Left aims elsewhere.
    let left_dt = ray_aimed_at_desktop(&state, Vec2::new(0.2, 0.2));
    let right_dt = ray_aimed_at_desktop(&state, Vec2::new(0.8, 0.8));
    state.tick(&wrist_frame(21, left_dt, right_dt), &cfg, &mut cmds);
    track_lasers(&cmds, &mut vis);
    assert_eq!(vis, [true, true]);
    assert_eq!(state.high_priority_hands(), [true, true]);
    assert_eq!(state.active_hand, Hand::Right);

    // Move only Left (non-active) across Desktop -> zero MoveMouseAbs.
    let left_dt2 = ray_aimed_at_desktop(&state, Vec2::new(0.3, 0.7));
    state.tick(&wrist_frame(32, left_dt2, right_dt), &cfg, &mut cmds);
    assert!(
        !cmds
            .iter()
            .any(|c| matches!(c, AppCommand::MoveMouseAbs { .. })),
        "non-active hand must not drive desktop cursor"
    );

    // Left pulls trigger on Desktop -> first press switches active_hand ONLY (no click).
    let mut left_press = left_dt2;
    left_press.trigger_value = 0.9;
    state.tick(&wrist_frame(43, left_press, right_dt), &cfg, &mut cmds);
    assert_eq!(state.active_hand, Hand::Left);
    assert!(
        !cmds
            .iter()
            .any(|c| matches!(c, AppCommand::MouseButton { .. })),
        "first trigger on desktop by non-active hand must not click"
    );

    // Locked desktop clears laser & high-priority for that hand.
    state.window_mut(0).unwrap().locked = true;
    state.tick(
        &wrist_frame(54, left_dt2, ControllerSample::default()),
        &cfg,
        &mut cmds,
    );
    track_lasers(&cmds, &mut vis);
    assert_eq!(vis, [false, false]);
    assert_eq!(state.high_priority_hands(), [false, false]);
}
