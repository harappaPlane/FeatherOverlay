use crate::common;

use common::{
    dual_monitors, ensure_window_zero, frame, ray_missing_all, single_monitor,
    wrist_cfg_zero_offset, wrist_frame, wrist_left_facing_hmd,
};
use domain::{
    AppCommand, AppConfig, AppState, ControllerSample, MAX_DESKTOP_WINDOWS, MonitorLayout,
    MonitorRect, OverlayId, math, new_command_buffer,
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
fn add_window_emits_custom_display_opacity_once() {
    let mut cfg = AppConfig::default();
    cfg.wrist.enabled = false;
    cfg.display.opacity = 0.65;
    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();

    ensure_window_zero(&mut state, &mut cmds);
    assert!(cmds.iter().any(|c| matches!(
        c,
        AppCommand::SetOverlayAlpha {
            target: OverlayId::Desktop(0),
            alpha,
        } if (*alpha - 0.65).abs() < 1e-6
    )));

    // Subsequent tick with unchanged config does not re-emit SetOverlayAlpha
    state.tick(&frame(20, ControllerSample::default()), &cfg, &mut cmds);
    assert!(!cmds.iter().any(|c| matches!(
        c,
        AppCommand::SetOverlayAlpha {
            target: OverlayId::Desktop(0),
            ..
        }
    )));
}

#[test]
fn monitor_layout_and_remap_updates_width_and_keyboard_pose() {
    let mut cfg = AppConfig::default();
    cfg.wrist.enabled = false;
    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
    ensure_window_zero(&mut state, &mut cmds);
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
    assert!(has_width(&cmds, OverlayId::Desktop(0), portrait_w));
    assert_ne!(state.keyboard_pose, old_kb_pose);
    assert!(cmds.contains(&AppCommand::SetOverlayTransform {
        target: OverlayId::Keyboard,
        transform: state.keyboard_pose,
    }));

    // Unchanged tick emits neither width nor keyboard transform
    state.tick(&frame(40, ControllerSample::default()), &cfg, &mut cmds);
    assert!(!has_width(&cmds, OverlayId::Desktop(0), portrait_w));
    assert!(!has_kb_transform(&cmds));

    // remap_window_monitors selects monitor 0 (landscape) then monitor 1 (portrait)
    let mut map0 = [None; MAX_DESKTOP_WINDOWS];
    map0[0] = Some(0);
    state.remap_window_monitors(dual_monitors(), map0);
    state.tick(&frame(60, ControllerSample::default()), &cfg, &mut cmds);
    assert!(has_width(&cmds, OverlayId::Desktop(0), land_w));
    assert!(has_kb_transform(&cmds));

    let mut map1 = [None; MAX_DESKTOP_WINDOWS];
    map1[0] = Some(1);
    state.remap_window_monitors(dual_monitors(), map1);
    state.tick(&frame(80, ControllerSample::default()), &cfg, &mut cmds);
    assert_eq!(state.window(0).unwrap().monitor_idx, 1);
    assert!(has_width(&cmds, OverlayId::Desktop(0), portrait_w));
    assert!(has_kb_transform(&cmds));

    // Disconnected monitor (None with out-of-range idx) falls back to primary (0);
    // hidden keyboard emits width only.
    state.tick(&frame(100, show_kb), &cfg, &mut cmds);
    assert!(!state.keyboard_visible);
    state.remap_window_monitors(single_monitor(), [None; MAX_DESKTOP_WINDOWS]);
    assert_eq!(state.window(0).unwrap().monitor_idx, 0);
    state.tick(&frame(120, ControllerSample::default()), &cfg, &mut cmds);
    assert!(has_width(&cmds, OverlayId::Desktop(0), land_w));
    assert!(!has_kb_transform(&cmds));
}

#[test]
fn external_hot_reload_syncs_keyboard_and_wrist_dimensions() {
    let mut cfg = wrist_cfg_zero_offset();
    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
    ensure_window_zero(&mut state, &mut cmds);
    let left = wrist_left_facing_hmd();
    let show_kb = ControllerSample {
        valid: true,
        toggle_keyboard: true,
        ..Default::default()
    };
    state.tick(&wrist_frame(100, left, show_kb), &cfg, &mut cmds);
    assert!(state.keyboard_visible && state.wrist.visible);
    state.tick(&wrist_frame(120, left, ray_missing_all()), &cfg, &mut cmds);

    cfg.keyboard.width_meters = 1.15;
    state.tick(&wrist_frame(140, left, ray_missing_all()), &cfg, &mut cmds);
    assert!(has_width(&cmds, OverlayId::Keyboard, 1.15));
    assert!(has_kb_transform(&cmds));

    let pose_before_tilt = state.keyboard_pose;
    cfg.keyboard.tilt_degrees = 45.0;
    state.tick(&wrist_frame(160, left, ray_missing_all()), &cfg, &mut cmds);
    assert_ne!(state.keyboard_pose, pose_before_tilt);
    assert!(cmds.contains(&AppCommand::SetOverlayTransform {
        target: OverlayId::Keyboard,
        transform: state.keyboard_pose,
    }));

    cfg.wrist.width_meters = 0.18;
    state.tick(&wrist_frame(180, left, ray_missing_all()), &cfg, &mut cmds);
    assert!(has_width(&cmds, OverlayId::Wrist, 0.18));
    state.tick(&wrist_frame(200, left, ray_missing_all()), &cfg, &mut cmds);
    assert!(!has_width(&cmds, OverlayId::Wrist, 0.18));

    state.tick(&wrist_frame(220, left, show_kb), &cfg, &mut cmds);
    assert!(!state.keyboard_visible);
    cfg.keyboard.width_meters = 0.95;
    state.tick(&wrist_frame(240, left, ray_missing_all()), &cfg, &mut cmds);
    assert!(!has_width(&cmds, OverlayId::Keyboard, 0.95));
    state.tick(&wrist_frame(260, left, show_kb), &cfg, &mut cmds);
    assert!(has_width(&cmds, OverlayId::Keyboard, 0.95));
}
