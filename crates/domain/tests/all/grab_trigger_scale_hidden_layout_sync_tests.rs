use crate::common::{frame, single_monitor};
use crate::grab_scale_test_support::{affine_close, approx, base_cfg, has_width_tol, width_count};
use crate::grab_trigger_scale_layout_config_sync_tests::{bar_count, wide_monitor_layout};
use domain::{AppCommand, AppState, ControllerSample, OverlayId, math, new_command_buffer};
use glam::Affine3A;

#[test]
fn hidden_desktop_sync_defers_window_emissions_until_show() {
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
    let toggle = ControllerSample {
        valid: true,
        toggle_overlay: true,
        ..Default::default()
    };
    state.tick(&frame(22, toggle), &cfg, &mut cmds);
    state.tick(&frame(33, ControllerSample::default()), &cfg, &mut cmds);
    assert!(!state.desktop_visible);

    state.set_monitor_layout(wide_monitor_layout());
    let mut next_cfg = cfg;
    next_cfg.display.diagonal_meters = 1.80;
    state.tick(
        &frame(44, ControllerSample::default()),
        &next_cfg,
        &mut cmds,
    );

    let w0 = *state.window(0).expect("window 0");
    let w1 = *state.window(1).expect("window 1");
    assert!(approx(state.config.display.diagonal_meters, 1.80, 1e-6));
    assert!(approx(w0.custom_diagonal_meters.unwrap(), 2.0, 1e-6));
    let ex0 = math::size_from_diagonal(2.0, 2560, 1080).unwrap();
    let ex1 = math::size_from_diagonal(1.80, 2560, 1080).unwrap();
    assert!(approx(w0.size.0, ex0.0, 1e-4) && approx(w0.size.1, ex0.1, 1e-4));
    assert!(approx(w1.size.0, ex1.0, 1e-4) && approx(w1.size.1, ex1.1, 1e-4));
    assert!(!cmds.iter().any(|c| matches!(
        c,
        AppCommand::SetOverlayWidth {
            target: OverlayId::Desktop(0 | 1),
            ..
        }
    )));
    assert_eq!(bar_count(&cmds, 0) + bar_count(&cmds, 1), 0);

    state.tick(&frame(55, toggle), &next_cfg, &mut cmds);
    assert!(state.desktop_visible);
    assert_eq!(width_count(&cmds, OverlayId::Desktop(0)), 1);
    assert_eq!(width_count(&cmds, OverlayId::Desktop(1)), 1);
    assert!(has_width_tol(&cmds, OverlayId::Desktop(0), ex0.0, 1e-4));
    assert!(has_width_tol(&cmds, OverlayId::Desktop(1), ex1.0, 1e-4));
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
}
