use crate::common;

use common::{frame, ray_aimed_at_desktop, single_monitor};
use domain::{
    AppCommand, AppConfig, AppState, ControllerSample, InteractionMode, MouseBtn,
    new_command_buffer,
};
use glam::Vec2;

fn emitted_move(cmds: &[AppCommand]) -> Option<(i32, i32)> {
    cmds.iter().find_map(|c| match *c {
        AppCommand::MoveMouseAbs { x, y } => Some((x, y)),
        _ => None,
    })
}

#[test]
fn right_click_between_left_clicks_prevents_double_click_snap() {
    let mut cfg = AppConfig::default();
    cfg.input.pointer_smoothing = 0.0;
    cfg.wrist.enabled = false;
    let layout = single_monitor();
    let mut state = AppState::new(cfg, layout.clone());
    let mut cmds = new_command_buffer();
    common::ensure_window_zero(&mut state, &mut cmds);
    state.tick(&frame(0, ControllerSample::default()), &cfg, &mut cmds);

    let uv_first = Vec2::new(0.5, 0.5);
    let uv_second = Vec2::new(0.5 + 8.0 / 1919.0, 0.5);
    let mut click = ray_aimed_at_desktop(&state, uv_first);
    click.trigger_value = 0.9;
    state.tick(&frame(100, click), &cfg, &mut cmds);
    let first_abs = emitted_move(&cmds);
    click.trigger_value = 0.0;
    state.tick(&frame(110, click), &cfg, &mut cmds);
    assert_eq!(state.pointer.last_left_click_ms, Some(110));

    let mut right = ray_aimed_at_desktop(&state, uv_first);
    right.right_click_mod = true;
    right.trigger_value = 0.9;
    state.tick(&frame(140, right), &cfg, &mut cmds);
    assert!(cmds.contains(&AppCommand::MouseButton {
        button: MouseBtn::Right,
        pressed: true,
    }));
    assert_eq!(state.pointer.last_left_click_ms, None);
    assert_eq!(state.pointer.last_left_click_px, None);
    assert_eq!(state.pointer.last_left_click_abs, None);
    right.trigger_value = 0.0;
    state.tick(&frame(150, right), &cfg, &mut cmds);
    assert!(cmds.contains(&AppCommand::MouseButton {
        button: MouseBtn::Right,
        pressed: false,
    }));

    let first_px = layout.uv_to_virtual_px(0, uv_first).expect("first px");
    let expected_px = layout.uv_to_virtual_px(0, uv_second).expect("second px");
    let expected_abs = layout
        .uv_to_sendinput_abs(0, uv_second)
        .expect("second abs");
    let dx = expected_px.0 - first_px.0;
    let dy = expected_px.1 - first_px.1;
    assert!(
        dx * dx + dy * dy <= (cfg.input.double_click_snap_radius_px as i32).pow(2),
        "test precondition: second click must lie inside snap radius"
    );
    assert_ne!(first_abs, Some(expected_abs));

    let mut second_left = ray_aimed_at_desktop(&state, uv_second);
    second_left.trigger_value = 0.9;
    state.tick(&frame(200, second_left), &cfg, &mut cmds);
    assert_eq!(emitted_move(&cmds), Some(expected_abs));
    match state.mode {
        InteractionMode::ClickingOrDragging {
            press_screen_px, ..
        } => {
            assert_eq!(press_screen_px, expected_px);
        }
        other => panic!("expected desktop click, got {other:?}"),
    }
}
