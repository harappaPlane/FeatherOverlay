use crate::common::{frame, single_monitor};
use crate::grab_scale_test_support::{affine_close, approx, base_cfg, has_width_tol};
use domain::{
    AppCommand, AppState, ControllerSample, MonitorLayout, MonitorRect, OverlayId, math,
    new_command_buffer,
};
use glam::Affine3A;

fn wide_monitor_layout() -> MonitorLayout {
    MonitorLayout::from_monitors(&[MonitorRect {
        left: 0,
        top: 0,
        width: 2560,
        height: 1080,
        is_primary: true,
    }])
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

    assert!(has_width_tol(&cmds, OverlayId::Desktop(0), w0.size.0, 1e-4));
    assert!(cmds.iter().any(|c| matches!(
        c,
        AppCommand::SetOverlayTransform {
            target: OverlayId::DesktopBar(0),
            transform,
        } if affine_close(*transform, w0.bar_pose, 1e-4)
    )));
    assert!(has_width_tol(&cmds, OverlayId::Desktop(1), w1.size.0, 1e-4));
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
    assert!(!cmds.iter().any(|c| matches!(
        c,
        AppCommand::SetOverlayWidth {
            target: OverlayId::Desktop(0) | OverlayId::Desktop(1),
            ..
        }
    )));
}
