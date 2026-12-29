use crate::grab_scale_custom_support::custom_and_default_windows;
use crate::grab_scale_test_support::{affine_close, approx, base_cfg, has_width_tol, tick_right};
use domain::{
    AppCommand, ControllerSample, MAX_DESKTOP_WINDOWS, MonitorLayout, MonitorRect, OverlayId,
    desktop_bar_relative_pose, math,
};

fn portrait_layout() -> MonitorLayout {
    MonitorLayout::from_monitors(&[
        MonitorRect {
            left: 0,
            top: 0,
            width: 1920,
            height: 1080,
            is_primary: true,
        },
        MonitorRect {
            left: 1920,
            top: 0,
            width: 1080,
            height: 1920,
            is_primary: false,
        },
    ])
}

#[test]
fn monitor_switch_and_remap_preserve_custom_diagonal() {
    let cfg = base_cfg();
    let (cfg, mut state, mut cmds, mut t, custom) =
        custom_and_default_windows(cfg, portrait_layout());
    let expected_custom = cfg.display.diagonal_meters * (cfg.input.grab_scale_speed * 0.1).exp();
    assert!(approx(custom, expected_custom, 1e-4));
    assert_eq!(state.window(1).unwrap().monitor_idx, 1);

    state.focused_window = Some(0);
    let switch = ControllerSample {
        valid: true,
        switch_monitor: true,
        ..Default::default()
    };
    tick_right(&mut state, &cfg, &mut cmds, &mut t, switch);
    let w0 = *state.window(0).unwrap();
    let portrait_size = math::size_from_diagonal(custom, 1080, 1920).unwrap();
    assert_eq!(w0.monitor_idx, 1);
    assert!(approx(w0.custom_diagonal_meters.unwrap(), custom, 1e-6));
    assert!(approx(w0.size.0, portrait_size.0, 1e-4));
    assert!(approx(w0.size.1, portrait_size.1, 1e-4));
    assert!(affine_close(
        w0.bar_pose,
        desktop_bar_relative_pose(w0.pose, w0.size.1),
        1e-4
    ));
    assert!(has_width_tol(
        &cmds,
        OverlayId::Desktop(0),
        portrait_size.0,
        1e-4
    ));
    assert!(cmds.iter().any(|c| matches!(
        c,
        AppCommand::AttachWindowMonitor {
            window_id: 0,
            monitor_idx: 1,
            ..
        }
    )));
    assert!(!cmds.iter().any(|c| matches!(
        c,
        AppCommand::SetOverlayWidth {
            target: OverlayId::Desktop(1),
            ..
        }
    )));

    let mut remap = [None; MAX_DESKTOP_WINDOWS];
    remap[0] = Some(0);
    remap[1] = Some(1);
    state.remap_window_monitors(portrait_layout(), remap);
    tick_right(
        &mut state,
        &cfg,
        &mut cmds,
        &mut t,
        ControllerSample::default(),
    );

    let w0 = *state.window(0).unwrap();
    let w1 = *state.window(1).unwrap();
    let w0_size = math::size_from_diagonal(custom, 1920, 1080).unwrap();
    let w1_size = math::size_from_diagonal(cfg.display.diagonal_meters, 1080, 1920).unwrap();
    assert_eq!(w0.monitor_idx, 0);
    assert!(approx(w0.custom_diagonal_meters.unwrap(), custom, 1e-6));
    assert!(approx(w0.size.0, w0_size.0, 1e-4));
    assert!(approx(w0.size.1, w0_size.1, 1e-4));
    assert!(w1.custom_diagonal_meters.is_none());
    assert_eq!(w1.monitor_idx, 1);
    assert!(approx(w1.size.0, w1_size.0, 1e-4));
    assert!(approx(w1.size.1, w1_size.1, 1e-4));
    assert!(has_width_tol(&cmds, OverlayId::Desktop(0), w0_size.0, 1e-4));
    assert!(has_width_tol(&cmds, OverlayId::Desktop(1), w1_size.0, 1e-4));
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
