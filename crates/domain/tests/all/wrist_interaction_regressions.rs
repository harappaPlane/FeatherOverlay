use crate::common;

use common::{
    aim_at_wrist_button, aim_at_wrist_uv, ray_missing_all, single_monitor, tap_wrist_button,
    wrist_cfg_zero_offset, wrist_frame, wrist_left_facing_hmd,
};
use domain::wrist::wrist_world_transform;
use domain::{AppCommand, AppState, OverlayId, WristButtonAction, WristView, new_command_buffer};
use glam::Vec2;

#[test]
fn wrist_leave_clears_hover_and_press_and_redraws() {
    let cfg = wrist_cfg_zero_offset();
    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
    let left = wrist_left_facing_hmd();
    let wrist_world = wrist_world_transform(left.pose, &cfg.wrist);
    let btn = WristButtonAction::ToggleQuickSettings;
    let aim_btn = aim_at_wrist_button(wrist_world, &cfg, btn, WristView::Home);

    // Hover button then stabilize so RedrawWristUi is quiet
    state.tick(&wrist_frame(100, left, aim_btn), &cfg, &mut cmds);
    assert_eq!(state.wrist.hovered_btn, Some(btn));
    state.tick(&wrist_frame(120, left, aim_btn), &cfg, &mut cmds);
    assert!(!cmds.contains(&AppCommand::RedrawWristUi));

    // Move laser off wrist while wrist stays visible -> clears hover and redraws once
    state.tick(&wrist_frame(140, left, ray_missing_all()), &cfg, &mut cmds);
    assert!(state.wrist.visible);
    assert_eq!(state.wrist.hovered_btn, None);
    assert_eq!(state.wrist.pressed_btn, None);
    assert!(cmds.contains(&AppCommand::RedrawWristUi));
    state.tick(&wrist_frame(160, left, ray_missing_all()), &cfg, &mut cmds);
    assert!(!cmds.contains(&AppCommand::RedrawWristUi));

    // Press button, stabilize, then leave wrist while trigger stays held
    let mut held = aim_btn;
    held.trigger_value = 0.9;
    state.tick(&wrist_frame(180, left, held), &cfg, &mut cmds);
    assert_eq!(state.wrist.pressed_btn, Some(btn));
    state.tick(&wrist_frame(200, left, held), &cfg, &mut cmds);
    assert!(!cmds.contains(&AppCommand::RedrawWristUi));

    let mut away_held = ray_missing_all();
    away_held.trigger_value = 0.9;
    state.tick(&wrist_frame(220, left, away_held), &cfg, &mut cmds);
    assert!(state.wrist.visible);
    assert_eq!(state.wrist.hovered_btn, None);
    assert_eq!(state.wrist.pressed_btn, None);
    assert!(cmds.contains(&AppCommand::RedrawWristUi));

    // Re-entering button while still holding trigger and releasing must not trigger action
    state.tick(&wrist_frame(240, left, held), &cfg, &mut cmds);
    assert_eq!(state.wrist.pressed_btn, None);
    state.tick(&wrist_frame(260, left, aim_btn), &cfg, &mut cmds);
    assert_eq!(state.wrist.view, WristView::Home);
}

#[test]
fn wrist_toggle_keyboard_ignored_while_desktop_hidden() {
    let cfg = wrist_cfg_zero_offset();
    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
    common::ensure_window_zero(&mut state, &mut cmds);
    let left = wrist_left_facing_hmd();
    let mut t = 100_u64;

    state.tick(&wrist_frame(t, left, ray_missing_all()), &cfg, &mut cmds);
    assert!(state.is_desktop_visible() && state.wrist.visible);

    // Hide desktop via wrist button
    tap_wrist_button(
        &mut state,
        &cfg,
        left,
        WristButtonAction::ToggleDesktop,
        &mut t,
        &mut cmds,
    );
    assert!(!state.is_desktop_visible());

    // Tapping ToggleKeyboard while desktop is hidden must not show keyboard
    let kb_cmds = tap_wrist_button(
        &mut state,
        &cfg,
        left,
        WristButtonAction::ToggleKeyboard,
        &mut t,
        &mut cmds,
    );
    assert!(!state.keyboard_visible);
    assert!(!kb_cmds.contains(&AppCommand::SetOverlayVisible {
        target: OverlayId::Keyboard,
        visible: true,
    }));

    // Re-showing desktop allows ToggleKeyboard to open keyboard normally
    tap_wrist_button(
        &mut state,
        &cfg,
        left,
        WristButtonAction::ToggleDesktop,
        &mut t,
        &mut cmds,
    );
    let open_cmds = tap_wrist_button(
        &mut state,
        &cfg,
        left,
        WristButtonAction::ToggleKeyboard,
        &mut t,
        &mut cmds,
    );
    assert!(state.keyboard_visible);
    assert!(open_cmds.contains(&AppCommand::SetOverlayVisible {
        target: OverlayId::Keyboard,
        visible: true,
    }));
}

#[test]
fn wrist_margin_slide_onto_button_does_not_fire_until_repull() {
    let cfg = wrist_cfg_zero_offset();
    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
    let left = wrist_left_facing_hmd();
    let wrist_world = wrist_world_transform(left.pose, &cfg.wrist);

    // Pull trigger on wrist margin (top clock region, no button)
    let mut on_margin = aim_at_wrist_uv(wrist_world, &cfg, Vec2::new(0.5, 0.2));
    on_margin.trigger_value = 0.9;
    state.tick(&wrist_frame(100, left, on_margin), &cfg, &mut cmds);
    assert_eq!(state.wrist.hovered_btn, None);
    assert_eq!(state.wrist.pressed_btn, None);

    // Slide onto ToggleQuickSettings while holding trigger, then release -> no action
    let btn = WristButtonAction::ToggleQuickSettings;
    let mut on_btn = aim_at_wrist_button(wrist_world, &cfg, btn, WristView::Home);
    on_btn.trigger_value = 0.9;
    state.tick(&wrist_frame(120, left, on_btn), &cfg, &mut cmds);
    assert_eq!(state.wrist.hovered_btn, Some(btn));
    assert_eq!(state.wrist.pressed_btn, None);

    on_btn.trigger_value = 0.0;
    state.tick(&wrist_frame(140, left, on_btn), &cfg, &mut cmds);
    assert_eq!(state.wrist.view, WristView::Home);

    // Fresh press & release on button fires action normally
    let mut t = 140_u64;
    tap_wrist_button(&mut state, &cfg, left, btn, &mut t, &mut cmds);
    assert_eq!(state.wrist.view, WristView::QuickSettings);
}
