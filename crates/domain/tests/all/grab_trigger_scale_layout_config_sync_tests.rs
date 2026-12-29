use crate::common::{frame, single_monitor};
use crate::grab_scale_test_support::{affine_close, approx, base_cfg, has_width_tol, width_count};
use domain::{
    AppCommand, AppState, ControllerSample, MonitorLayout, MonitorRect, OverlayId, math,
    new_command_buffer,
};
use glam::Affine3A;

pub(crate) fn wide_monitor_layout() -> MonitorLayout {
    MonitorLayout::from_monitors(&[MonitorRect {
        left: 0,
        top: 0,
        width: 2560,
        height: 1080,
        is_primary: true,
    }])
}

pub(crate) fn bar_count(cmds: &[AppCommand], id: u8) -> usize {
    cmds.iter()
        .filter(|c| {
            matches!(
                c,
                AppCommand::SetOverlayTransform {
                    target: OverlayId::DesktopBar(w),
                    ..
                } if *w == id
            )
        })
        .count()
}

#[test]
fn layout_and_external_diagonal_change_same_tick_emits_all_windows() {
    let mut cfg = base_cfg();
    cfg.display.diagonal_meters = 1.38;
    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
    assert_eq!(state.add_window(Affine3A::IDENTITY, &mut cmds), Some(0));
    assert_eq!(state.add_window(Affine3A::IDENTITY, &mut cmds), Some(1));
    state.tick(&frame(11, ControllerSample::default()), &cfg, &mut cmds);

    state
        .window_mut(0)
        .expect("window 0")
        .custom_diagonal_meters = Some(2.0);
    state.set_monitor_layout(wide_monitor_layout());

    let mut next_cfg = cfg;
    next_cfg.display.diagonal_meters = 1.80;
    state.tick(
        &frame(22, ControllerSample::default()),
        &next_cfg,
        &mut cmds,
    );

    assert!(approx(state.config.display.diagonal_meters, 1.80, 1e-6));
    let w0 = *state.window(0).expect("window 0");
    let w1 = *state.window(1).expect("window 1");
    assert!(approx(w0.custom_diagonal_meters.unwrap(), 2.0, 1e-6));
    assert!(w1.custom_diagonal_meters.is_none());
    let expected_w0 = math::size_from_diagonal(2.0, 2560, 1080).unwrap();
    let expected_w1 = math::size_from_diagonal(1.80, 2560, 1080).unwrap();
    assert!(approx(w0.size.0, expected_w0.0, 1e-4));
    assert!(approx(w0.size.1, expected_w0.1, 1e-4));
    assert!(approx(w1.size.0, expected_w1.0, 1e-4));
    assert!(approx(w1.size.1, expected_w1.1, 1e-4));

    assert_eq!(width_count(&cmds, OverlayId::Desktop(0)), 1);
    assert_eq!(width_count(&cmds, OverlayId::Desktop(1)), 1);
    assert!(has_width_tol(&cmds, OverlayId::Desktop(0), w0.size.0, 1e-4));
    assert!(has_width_tol(&cmds, OverlayId::Desktop(1), w1.size.0, 1e-4));
    assert_eq!(bar_count(&cmds, 0), 1);
    assert_eq!(bar_count(&cmds, 1), 1);
    assert!(cmds.iter().any(|c| matches!(
        c,
        AppCommand::SetOverlayTransform {
            target: OverlayId::DesktopBar(0),
            transform,
        } if affine_close(*transform, w0.bar_pose, 1e-4)
    )));
    assert!(cmds.iter().any(|c| matches!(
        c,
        AppCommand::SetOverlayTransform {
            target: OverlayId::DesktopBar(1),
            transform,
        } if affine_close(*transform, w1.bar_pose, 1e-4)
    )));

    // The followed tick with unchanged config must not re-emit either window.
    state.tick(
        &frame(33, ControllerSample::default()),
        &next_cfg,
        &mut cmds,
    );
    assert_eq!(width_count(&cmds, OverlayId::Desktop(0)), 0);
    assert_eq!(width_count(&cmds, OverlayId::Desktop(1)), 0);
    assert_eq!(bar_count(&cmds, 0), 0);
    assert_eq!(bar_count(&cmds, 1), 0);
}

#[test]
fn keyboard_visible_layout_and_diagonal_sync_updates_pose_once() {
    let mut cfg = base_cfg();
    cfg.display.diagonal_meters = 1.38;
    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
    assert_eq!(state.add_window(Affine3A::IDENTITY, &mut cmds), Some(0));
    state.tick(&frame(11, ControllerSample::default()), &cfg, &mut cmds);
    let show = ControllerSample {
        valid: true,
        toggle_keyboard: true,
        ..Default::default()
    };
    state.tick(&frame(22, show), &cfg, &mut cmds);
    state.tick(&frame(33, ControllerSample::default()), &cfg, &mut cmds);
    assert!(state.keyboard_visible);
    let old_pose = state.keyboard_pose;

    state.set_monitor_layout(wide_monitor_layout());
    let mut next_cfg = cfg;
    next_cfg.display.diagonal_meters = 1.80;
    state.tick(
        &frame(44, ControllerSample::default()),
        &next_cfg,
        &mut cmds,
    );

    let w0 = *state.window(0).expect("window 0");
    let spec =
        domain::KeyboardLayout::for_preset(next_cfg.keyboard.layout, next_cfg.keyboard.size).spec();
    let expected = math::keyboard_relative_pose_for_aspect(
        w0.pose,
        w0.size.1,
        spec.effective_width_meters(next_cfg.keyboard.width_meters),
        spec.aspect_ratio(),
        next_cfg.keyboard.tilt_degrees,
    );
    assert!(approx(state.config.display.diagonal_meters, 1.80, 1e-6));
    assert_ne!(state.keyboard_pose, old_pose);
    assert!(affine_close(state.keyboard_pose, expected, 1e-4));
    let kb_transforms = cmds
        .iter()
        .filter(|c| {
            matches!(
                c,
                AppCommand::SetOverlayTransform {
                    target: OverlayId::Keyboard,
                    ..
                }
            )
        })
        .count();
    assert_eq!(kb_transforms, 1);
    assert!(cmds.iter().any(|c| matches!(
        c,
        AppCommand::SetOverlayTransform {
            target: OverlayId::Keyboard,
            transform,
        } if affine_close(*transform, expected, 1e-4)
    )));
}
