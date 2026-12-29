use domain::{AppConfig, ConfigError};

#[test]
fn config_defaults_and_inclusive_boundaries_pass() {
    assert_eq!(AppConfig::default().validate(), Ok(()));

    let mut min_cfg = AppConfig::default();
    min_cfg.display.diagonal_meters = 0.2;
    min_cfg.display.opacity = 0.1;
    min_cfg.performance.input_fps = 30;
    min_cfg.performance.capture_fps = 5;
    min_cfg.performance.idle_fps = 5;
    min_cfg.input.trigger_press_threshold = 0.5;
    min_cfg.input.trigger_release_threshold = 0.1;
    min_cfg.input.double_click_window_ms = 50;
    min_cfg.input.double_click_snap_radius_px = 0;
    min_cfg.input.scroll_sensitivity = 0.1;
    min_cfg.input.stick_deadzone = 0.05;
    min_cfg.input.grab_depth_speed = 0.2;
    min_cfg.input.grab_min_distance = 0.2;
    min_cfg.input.grab_max_distance = 1.0;
    min_cfg.keyboard.width_meters = 0.2;
    min_cfg.keyboard.tilt_degrees = 0.0;
    min_cfg.wrist.width_meters = 0.05;
    min_cfg.wrist.show_angle_deg = 20.0;
    min_cfg.wrist.hide_angle_deg = 25.0;
    min_cfg.wrist.battery_poll_sec = 5;
    assert_eq!(min_cfg.validate(), Ok(()));

    let mut max_cfg = AppConfig::default();
    max_cfg.display.diagonal_meters = 10.0;
    max_cfg.display.opacity = 1.0;
    max_cfg.performance.input_fps = 240;
    max_cfg.performance.capture_fps = 144;
    max_cfg.performance.idle_fps = 30;
    max_cfg.input.trigger_press_threshold = 0.99;
    max_cfg.input.trigger_release_threshold = 0.94;
    max_cfg.input.double_click_window_ms = 800;
    max_cfg.input.double_click_snap_radius_px = 50;
    max_cfg.input.scroll_sensitivity = 10.0;
    max_cfg.input.stick_deadzone = 0.5;
    max_cfg.input.grab_depth_speed = 5.0;
    max_cfg.input.grab_min_distance = 1.0;
    max_cfg.input.grab_max_distance = 10.0;
    max_cfg.keyboard.width_meters = 3.0;
    max_cfg.keyboard.tilt_degrees = 60.0;
    max_cfg.wrist.width_meters = 0.40;
    max_cfg.wrist.show_angle_deg = 80.0;
    max_cfg.wrist.hide_angle_deg = 90.0;
    max_cfg.wrist.battery_poll_sec = 60;
    assert_eq!(max_cfg.validate(), Ok(()));

    // Exact release == press - 0.05 boundary (including f32-sensitive pairs like 0.85/0.80)
    for (press, release) in [(0.85_f32, 0.80_f32), (0.80, 0.75), (0.50, 0.45)] {
        let mut exact = AppConfig::default();
        exact.input.trigger_press_threshold = press;
        exact.input.trigger_release_threshold = release;
        assert_eq!(
            exact.validate(),
            Ok(()),
            "expected press={press}, release={release} to pass"
        );
    }
}
#[test]
fn config_rejects_invalid_invariants_and_out_of_range() {
    for (press, release) in [(0.85_f32, 0.81_f32), (0.80, 0.76)] {
        let mut bad = AppConfig::default();
        bad.input.trigger_press_threshold = press;
        bad.input.trigger_release_threshold = release;
        assert!(
            matches!(bad.validate(), Err(ConfigError::InvalidInvariant { .. })),
            "expected press={press}, release={release} to fail"
        );
    }

    let mut bad = AppConfig::default();
    bad.input.grab_min_distance = 1.0;
    bad.input.grab_max_distance = 1.0;
    assert!(matches!(
        bad.validate(),
        Err(ConfigError::InvalidInvariant { .. })
    ));

    let mut bad = AppConfig::default();
    bad.wrist.show_angle_deg = 50.0;
    bad.wrist.hide_angle_deg = 54.9;
    assert!(matches!(
        bad.validate(),
        Err(ConfigError::InvalidInvariant { .. })
    ));

    let invalid_mutators: [fn(&mut AppConfig); 14] = [
        |c| c.display.diagonal_meters = 0.19,
        |c| c.display.opacity = 1.01,
        |c| c.display.opacity = f32::NAN,
        |c| c.input.grab_depth_speed = f32::INFINITY,
        |c| c.input.grab_scale_speed = 0.49,
        |c| c.input.stick_deadzone = f32::NEG_INFINITY,
        |c| c.performance.input_fps = 29,
        |c| c.performance.capture_fps = 145,
        |c| c.performance.idle_fps = 31,
        |c| c.keyboard.width_meters = 3.01,
        |c| c.keyboard.tilt_degrees = -0.1,
        |c| c.wrist.width_meters = 0.41,
        |c| c.wrist.battery_poll_sec = 61,
        |c| c.input.double_click_snap_radius_px = 51,
    ];
    for mutate in invalid_mutators {
        let mut c = AppConfig::default();
        mutate(&mut c);
        assert!(matches!(c.validate(), Err(ConfigError::OutOfRange { .. })));
    }
}

/// `hide == show + 5.0` must pass despite `f32` decimal rounding (P1-10).
#[test]
fn hide_angle_plus_five_decimal_boundaries_pass() {
    let valid_pairs = [
        (27.01_f32, 32.01_f32),
        (20.01, 25.01),
        (60.03, 65.03),
        (50.0, 55.0),
        (20.0, 25.0),
        (80.0, 85.0),
    ];
    for (show, hide) in valid_pairs {
        let mut cfg = AppConfig::default();
        cfg.wrist.show_angle_deg = show;
        cfg.wrist.hide_angle_deg = hide;
        assert_eq!(cfg.validate(), Ok(()), "show={show}, hide={hide}");
    }
}

/// Every 0.01-degree `show` in `20.00..=80.00`, `hide` from `f64` then `f32`.
#[test]
fn hide_angle_plus_five_sweep_all_pass() {
    let mut checked = 0u32;
    for k in 0..=6000u32 {
        let show_f64 = 20.0_f64 + f64::from(k) * 0.01;
        let show = show_f64 as f32;
        let hide = (show_f64 + 5.0) as f32;
        let mut cfg = AppConfig::default();
        cfg.wrist.show_angle_deg = show;
        cfg.wrist.hide_angle_deg = hide;
        assert_eq!(cfg.validate(), Ok(()), "show={show}, hide={hide}, k={k}");
        checked += 1;
    }
    assert!(checked > 0, "sweep did not execute any iteration");
    assert_eq!(checked, 6001, "sweep must cover k = 0..=6000");
}

/// Clearly-below-tolerance pairs stay `InvalidInvariant`; below-min stays `OutOfRange`.
#[test]
fn hide_angle_below_tolerance_is_rejected() {
    let invariant_pairs = [
        (27.01_f32, 32.00_f32),
        (50.0, 54.999),
        (20.1, 25.099),
        (80.0, 84.999),
    ];
    for (show, hide) in invariant_pairs {
        let mut cfg = AppConfig::default();
        cfg.wrist.show_angle_deg = show;
        cfg.wrist.hide_angle_deg = hide;
        assert!(
            matches!(cfg.validate(), Err(ConfigError::InvalidInvariant { .. })),
            "expected show={show}, hide={hide} to be InvalidInvariant"
        );
    }

    // 24.999 is below the inclusive 25.0 minimum, so range wins over invariant.
    let mut below_min = AppConfig::default();
    below_min.wrist.show_angle_deg = 20.0;
    below_min.wrist.hide_angle_deg = 24.999;
    assert!(matches!(
        below_min.validate(),
        Err(ConfigError::OutOfRange { .. })
    ));
}

/// Non-finite wrist angles must never slip past range validation.
#[test]
fn hide_angle_non_finite_values_are_out_of_range() {
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let mut bad_show = AppConfig::default();
        bad_show.wrist.show_angle_deg = bad;
        assert!(matches!(
            bad_show.validate(),
            Err(ConfigError::OutOfRange { .. })
        ));

        let mut bad_hide = AppConfig::default();
        bad_hide.wrist.hide_angle_deg = bad;
        assert!(matches!(
            bad_hide.validate(),
            Err(ConfigError::OutOfRange { .. })
        ));
    }
}
