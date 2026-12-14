mod common;

use common::{
    dual_monitors, frame, ray_missing_all, single_monitor, wrist_cfg_zero_offset, wrist_frame,
    wrist_left_facing_hmd,
};
use domain::{
    AppCommand, AppConfig, AppState, ControllerSample, MonitorLayout, MonitorRect, OverlayId, math,
    new_command_buffer,
};

fn has_width(cmds: &[AppCommand], target: OverlayId, expected: f32) -> bool {
    cmds.iter().any(|c| {
        matches!(
            c,
            AppCommand::SetOverlayWidth { target: t, width_meters }
                if *t == target && (*width_meters - expected).abs() < 1e-5
        )
    })
}

fn has_kb_transform(cmds: &[AppCommand]) -> bool {
    cmds.iter().any(|c| {
        matches!(
            c,
            AppCommand::SetOverlayTransform {
                target: OverlayId::Keyboard,
                ..
            }
        )
    })
}

#[test]
fn initial_tick_emits_custom_display_opacity() {
    let mut cfg = AppConfig::default();
    cfg.wrist.enabled = false;
    cfg.display.opacity = 0.65;
    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();

    state.tick(&frame(0, ControllerSample::default()), &cfg, &mut cmds);
    assert!(cmds.iter().any(|c| matches!(
        c,
        AppCommand::SetOverlayAlpha {
            target: OverlayId::Desktop,
            alpha,
        } if (*alpha - 0.65).abs() < 1e-6
    )));

    // Subsequent tick with unchanged config does not re-emit SetOverlayAlpha
    state.tick(&frame(20, ControllerSample::default()), &cfg, &mut cmds);
    assert!(!cmds.iter().any(|c| matches!(
        c,
        AppCommand::SetOverlayAlpha {
            target: OverlayId::Desktop,
            ..
        }
    )));
}

#[test]
fn monitor_layout_and_selection_updates_width_and_keyboard_pose() {
    let mut cfg = AppConfig::default();
    cfg.wrist.enabled = false;
    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
    let show_kb = ControllerSample {
        valid: true,
        toggle_keyboard: true,
        ..Default::default()
    };
    state.tick(&frame(0, show_kb), &cfg, &mut cmds);
    assert!(state.keyboard_visible);
    let old_kb_pose = state.keyboard_pose;

    let portrait_w = math::size_from_diagonal(cfg.display.diagonal_meters, 1080, 1920)
        .unwrap()
        .0;
    let land_w = math::size_from_diagonal(cfg.display.diagonal_meters, 1920, 1080)
        .unwrap()
        .0;

    // set_monitor_layout switches 16:9 -> 9:16 portrait
    let portrait = MonitorLayout::from_monitors(&[MonitorRect {
        left: 0,
        top: 0,
        width: 1080,
        height: 1920,
        is_primary: true,
    }]);
    state.set_monitor_layout(portrait);
    state.tick(&frame(20, ControllerSample::default()), &cfg, &mut cmds);
    assert!(has_width(&cmds, OverlayId::Desktop, portrait_w));
    assert_ne!(state.keyboard_pose, old_kb_pose);
    assert!(cmds.contains(&AppCommand::SetOverlayTransform {
        target: OverlayId::Keyboard,
        transform: state.keyboard_pose,
    }));

    // Unchanged tick emits neither width nor keyboard transform
    state.tick(&frame(40, ControllerSample::default()), &cfg, &mut cmds);
    assert!(!has_width(&cmds, OverlayId::Desktop, portrait_w));
    assert!(!has_kb_transform(&cmds));

    // set_monitor_layout_and_select & select_monitor flush width + keyboard pose
    state.set_monitor_layout_and_select(dual_monitors(), 0);
    state.tick(&frame(60, ControllerSample::default()), &cfg, &mut cmds);
    assert!(has_width(&cmds, OverlayId::Desktop, land_w));
    assert!(has_kb_transform(&cmds));

    state.select_monitor(1);
    state.tick(&frame(80, ControllerSample::default()), &cfg, &mut cmds);
    assert_eq!(state.current_monitor_idx, 1);
    assert!(has_width(&cmds, OverlayId::Desktop, portrait_w));
    assert!(has_kb_transform(&cmds));

    // Out-of-range clamps to 0; hidden keyboard emits width only
    state.tick(&frame(100, show_kb), &cfg, &mut cmds);
    assert!(!state.keyboard_visible);
    state.select_monitor(99);
    assert_eq!(state.current_monitor_idx, 0);
    state.tick(&frame(120, ControllerSample::default()), &cfg, &mut cmds);
    assert!(has_width(&cmds, OverlayId::Desktop, land_w));
    assert!(!has_kb_transform(&cmds));
}

#[test]
fn external_hot_reload_syncs_keyboard_and_wrist_dimensions() {
    let mut cfg = wrist_cfg_zero_offset();
    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
    let left = wrist_left_facing_hmd();
    let show_kb = ControllerSample {
        valid: true,
        toggle_keyboard: true,
        ..Default::default()
    };
    state.tick(&wrist_frame(100, left, show_kb), &cfg, &mut cmds);
    assert!(state.keyboard_visible && state.wrist.visible);
    state.tick(&wrist_frame(120, left, ray_missing_all()), &cfg, &mut cmds);

    // keyboard.width_meters hot-reload
    cfg.keyboard.width_meters = 1.15;
    state.tick(&wrist_frame(140, left, ray_missing_all()), &cfg, &mut cmds);
    assert!(has_width(&cmds, OverlayId::Keyboard, 1.15));
    assert!(!has_kb_transform(&cmds));

    // keyboard.tilt_degrees hot-reload
    let pose_before_tilt = state.keyboard_pose;
    cfg.keyboard.tilt_degrees = 45.0;
    state.tick(&wrist_frame(160, left, ray_missing_all()), &cfg, &mut cmds);
    assert_ne!(state.keyboard_pose, pose_before_tilt);
    assert!(cmds.contains(&AppCommand::SetOverlayTransform {
        target: OverlayId::Keyboard,
        transform: state.keyboard_pose,
    }));

    // wrist.width_meters hot-reload (width change alone) and dedup on next tick
    cfg.wrist.width_meters = 0.18;
    state.tick(&wrist_frame(180, left, ray_missing_all()), &cfg, &mut cmds);
    assert!(has_width(&cmds, OverlayId::Wrist, 0.18));
    state.tick(&wrist_frame(200, left, ray_missing_all()), &cfg, &mut cmds);
    assert!(!has_width(&cmds, OverlayId::Wrist, 0.18));

    // Hidden keyboard defers width emission until keyboard is shown again
    state.tick(&wrist_frame(220, left, show_kb), &cfg, &mut cmds);
    assert!(!state.keyboard_visible);
    cfg.keyboard.width_meters = 0.95;
    state.tick(&wrist_frame(240, left, ray_missing_all()), &cfg, &mut cmds);
    assert!(!has_width(&cmds, OverlayId::Keyboard, 0.95));
    state.tick(&wrist_frame(260, left, show_kb), &cfg, &mut cmds);
    assert!(has_width(&cmds, OverlayId::Keyboard, 0.95));
}
