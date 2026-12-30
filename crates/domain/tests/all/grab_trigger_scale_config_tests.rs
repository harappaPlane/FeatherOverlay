use crate::common;
use crate::grab_scale_test_support::{base_cfg, setup_desktop_single};
use domain::settings::{SettingId, apply_setting_slider};
use domain::{AppCommand, AppConfig, ConfigError, InputConfig, new_command_buffer};

#[test]
fn grab_scale_defaults_and_widened_validation_bounds() {
    assert_eq!(InputConfig::default().grab_scale_speed, 2.0);
    assert_eq!(AppConfig::default().validate(), Ok(()));

    let mut min_cfg = AppConfig::default();
    min_cfg.display.diagonal_meters = 0.2;
    min_cfg.keyboard.width_meters = 0.2;
    min_cfg.wrist.width_meters = 0.05;
    min_cfg.input.grab_scale_speed = 0.5;
    assert_eq!(min_cfg.validate(), Ok(()));

    let mut max_cfg = AppConfig::default();
    max_cfg.display.diagonal_meters = 10.0;
    max_cfg.keyboard.width_meters = 3.0;
    max_cfg.wrist.width_meters = 0.40;
    max_cfg.input.grab_scale_speed = 5.0;
    assert_eq!(max_cfg.validate(), Ok(()));

    type BadBound = (&'static str, fn(&mut AppConfig));
    let bad_bounds: [BadBound; 12] = [
        ("display.diagonal_meters", |c| {
            c.display.diagonal_meters = 0.19
        }),
        ("display.diagonal_meters", |c| {
            c.display.diagonal_meters = 10.01
        }),
        ("display.diagonal_meters", |c| {
            c.display.diagonal_meters = f32::NAN
        }),
        ("keyboard.width_meters", |c| c.keyboard.width_meters = 0.19),
        ("keyboard.width_meters", |c| c.keyboard.width_meters = 3.01),
        ("wrist.width_meters", |c| c.wrist.width_meters = 0.049),
        ("wrist.width_meters", |c| c.wrist.width_meters = 0.401),
        ("wrist.width_meters", |c| c.wrist.width_meters = f32::NAN),
        ("input.grab_scale_speed", |c| {
            c.input.grab_scale_speed = 0.49
        }),
        ("input.grab_scale_speed", |c| {
            c.input.grab_scale_speed = 5.01
        }),
        ("input.grab_scale_speed", |c| {
            c.input.grab_scale_speed = f32::NAN
        }),
        ("input.grab_scale_speed", |c| {
            c.input.grab_scale_speed = f32::INFINITY
        }),
    ];
    let mut rejected = 0usize;
    for (field, mutate) in bad_bounds {
        let mut cfg = AppConfig::default();
        mutate(&mut cfg);
        assert!(
            matches!(
                cfg.validate(),
                Err(ConfigError::OutOfRange { field: f }) if f == field
            ),
            "field={field} must reject out-of-range value"
        );
        rejected += 1;
    }
    assert_eq!(rejected, bad_bounds.len());
}

#[test]
fn settings_diagonal_slider_clamps_to_widened_range() {
    let mut cfg = AppConfig::default();
    cfg.display.diagonal_meters = 0.25;
    let flags = apply_setting_slider(SettingId::DisplayDiagonalMeters, 0.0, &mut cfg);
    assert!(flags.changed);
    assert_eq!(cfg.display.diagonal_meters, 0.2);
    let flags = apply_setting_slider(SettingId::DisplayDiagonalMeters, 0.0, &mut cfg);
    assert!(!flags.changed);
    assert_eq!(cfg.display.diagonal_meters, 0.2);

    cfg.display.diagonal_meters = 9.95;
    let flags = apply_setting_slider(SettingId::DisplayDiagonalMeters, 1.0, &mut cfg);
    assert!(flags.changed);
    assert_eq!(cfg.display.diagonal_meters, 10.0);
    let flags = apply_setting_slider(SettingId::DisplayDiagonalMeters, 1.0, &mut cfg);
    assert!(!flags.changed);
    assert_eq!(cfg.display.diagonal_meters, 10.0);

    let flags = apply_setting_slider(SettingId::DisplayDiagonalMeters, -1.0, &mut cfg);
    assert!(flags.changed);
    assert_eq!(cfg.display.diagonal_meters, 0.2);
    let flags = apply_setting_slider(SettingId::DisplayDiagonalMeters, 2.0, &mut cfg);
    assert!(flags.changed);
    assert_eq!(cfg.display.diagonal_meters, 10.0);
    assert!(cfg.validate().is_ok());
}

#[test]
fn desktop_windows_start_without_custom_diagonal() {
    let cfg = base_cfg();
    let mut state = domain::AppState::new(cfg, common::single_monitor());
    let mut cmds = new_command_buffer();
    let id = common::ensure_window_zero(&mut state, &mut cmds);
    assert_eq!(id, 0);
    let win = state.window(0).expect("window 0");
    assert!(win.custom_diagonal_meters.is_none());
    let expected = domain::math::size_from_diagonal(cfg.display.diagonal_meters, 1920, 1080)
        .expect("default diagonal size");
    assert!((win.size.0 - expected.0).abs() < 1e-5);
    assert!((win.size.1 - expected.1).abs() < 1e-5);
    assert!(cmds.iter().any(|c| matches!(
        c,
        AppCommand::AttachWindowMonitor {
            window_id: 0,
            monitor_idx: 0,
            ..
        }
    )));

    let (_cfg, state2, _cmds2, _t) = setup_desktop_single(base_cfg());
    assert!(state2.window(0).unwrap().custom_diagonal_meters.is_none());
}
