use crate::common;

use common::pointer_haptics_support::{
    aim_key, any_haptic, assert_close, base_cfg, config_with, dir_yaw, has_haptic, open_keyboard,
    stddev, yaw_of,
};
use common::{frame, ray_aimed_at_desktop, single_monitor};
use domain::{
    AppCommand, AppState, ConfigError, ControllerSample, HapticKind, InteractionMode, MouseBtn,
    OverlayId, PointerFilter, new_command_buffer,
};
use glam::{Vec2, Vec3};

#[test]
fn pointer_smoothing_and_haptics_intensity_bounds_validate() {
    for ok in [0.0_f32, 0.70, 0.95] {
        assert_eq!(config_with(|i| i.pointer_smoothing = ok), Ok(()));
    }
    for bad in [-0.01_f32, 0.96, f32::NAN, f32::INFINITY] {
        let r = config_with(|i| i.pointer_smoothing = bad);
        assert!(
            matches!(r, Err(ConfigError::OutOfRange { .. })),
            "bad={bad}"
        );
    }
    for ok in [0.0_f32, 0.60, 1.0] {
        assert_eq!(config_with(|i| i.haptics_intensity = ok), Ok(()));
    }
    for bad in [-0.01_f32, 1.01, f32::NAN, f32::NEG_INFINITY] {
        let r = config_with(|i| i.haptics_intensity = bad);
        assert!(
            matches!(r, Err(ConfigError::OutOfRange { .. })),
            "bad={bad}"
        );
    }
    assert_eq!(config_with(|i| i.haptics_enabled = false), Ok(()));
}

#[test]
fn one_euro_filter_zero_smoothing_passes_through_identically() {
    let mut f = PointerFilter::default();
    let origin = Vec3::new(0.12, 1.5, -0.3);
    let dir = Vec3::new(0.2, -0.1, -0.974_679_4).normalize();
    assert_eq!(f.filter(origin, dir, 1.0 / 90.0, 0.0), (origin, dir));
    let origin2 = origin + Vec3::new(0.05, 0.0, 0.0);
    assert_eq!(f.filter(origin2, dir, 1.0 / 90.0, 0.0), (origin2, dir));
}

#[test]
fn one_euro_filter_attenuates_jitter_tracks_sweep_and_snaps_teleport() {
    let (smoothing, dt) = (0.70_f32, 1.0 / 90.0);
    let origin = Vec3::new(0.0, 1.4, -0.2);
    let mut filter = PointerFilter::default();
    let (mut raw_a, mut filt_a) = (Vec::new(), Vec::new());
    for tick in 0..180 {
        let raw_angle = if tick % 2 == 0 { 0.003 } else { -0.003 };
        let (_, d) = filter.filter(origin, dir_yaw(raw_angle), dt, smoothing);
        assert!(d.is_finite());
        if tick >= 20 {
            raw_a.push(raw_angle);
            filt_a.push(yaw_of(d));
        }
    }
    let (raw_sd, filt_sd) = (stddev(&raw_a), stddev(&filt_a));
    assert!(raw_sd > 1e-3);
    assert!(filt_sd < raw_sd * 0.6, "filt={filt_sd} raw={raw_sd}");

    let mut sweep = PointerFilter::default();
    let (mut raw, mut filtered) = (dir_yaw(0.0), dir_yaw(0.0));
    for tick in 0..=90 {
        raw = dir_yaw(0.6 * tick as f32 / 90.0);
        (_, filtered) = sweep.filter(Vec3::ZERO, raw, dt, smoothing);
    }
    assert!(
        filtered.dot(raw) > 0.98,
        "sweep stuck: {filtered:?} vs {raw:?}"
    );

    let mut teleport = PointerFilter::default();
    let (a, b) = (Vec3::new(0.0, 1.5, 0.0), Vec3::new(0.5, 1.5, 0.0));
    for _ in 0..10 {
        teleport.filter(a, dir_yaw(0.0), dt, smoothing);
    }
    let (o, d) = teleport.filter(b, dir_yaw(0.0), dt, smoothing);
    assert_close(o, b, "origin teleport");
    assert_close(d, dir_yaw(0.0), "dir hold");
    let jump = dir_yaw(std::f32::consts::FRAC_PI_3);
    assert!(jump.dot(dir_yaw(0.0)) < 0.85);
    let (o, d) = teleport.filter(b, jump, dt, smoothing);
    assert_close(o, b, "origin hold");
    assert_close(d, jump, "dir teleport");
}

#[test]
fn one_euro_filter_handles_non_finite_and_zero_dt_without_nan() {
    let origin = Vec3::new(0.1, 1.6, -0.2);
    let dir = dir_yaw(0.1);
    for bad_dt in [0.0_f32, f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -0.011] {
        let mut fresh = PointerFilter::default();
        let (o, d) = fresh.filter(origin, dir, bad_dt, 0.7);
        assert!(
            o.is_finite() && d.is_finite(),
            "fresh dt={bad_dt}: {o:?} {d:?}"
        );
        let mut warmed = PointerFilter::default();
        for _ in 0..10 {
            warmed.filter(origin, dir, 1.0 / 90.0, 0.7);
        }
        let (o, d) = warmed.filter(origin + Vec3::X, dir_yaw(0.2), bad_dt, 0.7);
        assert!(
            o.is_finite() && d.is_finite(),
            "warmed dt={bad_dt}: {o:?} {d:?}"
        );
    }
}

#[test]
fn keyboard_hover_press_and_desktop_click_emit_haptics() {
    let cfg = base_cfg();
    let (mut state, mut cmds) = (AppState::new(cfg, single_monitor()), new_command_buffer());
    common::ensure_window_zero(&mut state, &mut cmds);
    open_keyboard(&mut state, &cfg, &mut cmds);
    let mut on_a = aim_key(&state);
    state.tick(&frame(20, on_a), &cfg, &mut cmds);
    assert!(
        has_haptic(&cmds, HapticKind::KeyboardHoverTick),
        "keyboard hover tick missing"
    );
    on_a.trigger_value = 0.9;
    state.tick(&frame(30, on_a), &cfg, &mut cmds);
    assert!(has_haptic(&cmds, HapticKind::KeyPress), "keypress missing");

    let (mut state, mut cmds) = (AppState::new(cfg, single_monitor()), new_command_buffer());
    common::ensure_window_zero(&mut state, &mut cmds);
    state.tick(&frame(0, ControllerSample::default()), &cfg, &mut cmds);
    let mut click = ray_aimed_at_desktop(&state, Vec2::new(0.5, 0.5));
    click.trigger_value = 0.9;
    state.tick(&frame(10, click), &cfg, &mut cmds);
    assert!(has_haptic(&cmds, HapticKind::ButtonConfirm));
    assert!(cmds.contains(&AppCommand::MouseButton {
        button: MouseBtn::Left,
        pressed: true,
    }));
}

#[test]
fn haptics_disabled_or_zero_intensity_suppresses_all_trigger_haptic() {
    for (enabled, intensity) in [(false, 0.60), (true, 0.0)] {
        let mut cfg = base_cfg();
        cfg.input.haptics_enabled = enabled;
        cfg.input.haptics_intensity = intensity;
        cfg.keyboard.haptics_intensity = intensity;
        let (mut state, mut cmds) = (AppState::new(cfg, single_monitor()), new_command_buffer());
        common::ensure_window_zero(&mut state, &mut cmds);
        open_keyboard(&mut state, &cfg, &mut cmds);
        let mut on_a = aim_key(&state);
        state.tick(&frame(20, on_a), &cfg, &mut cmds);
        assert!(matches!(
            state.mode,
            InteractionMode::Hovering {
                target: OverlayId::Keyboard,
                ..
            }
        ));
        assert!(!any_haptic(&cmds));
        on_a.trigger_value = 0.9;
        state.tick(&frame(30, on_a), &cfg, &mut cmds);
        assert!(
            cmds.iter()
                .any(|c| matches!(c, AppCommand::KeyScanCode { pressed: true, .. }))
        );
        assert!(!any_haptic(&cmds));

        let (mut state, mut cmds) = (AppState::new(cfg, single_monitor()), new_command_buffer());
        common::ensure_window_zero(&mut state, &mut cmds);
        state.tick(&frame(0, ControllerSample::default()), &cfg, &mut cmds);
        let mut click = ray_aimed_at_desktop(&state, Vec2::new(0.5, 0.5));
        click.trigger_value = 0.9;
        state.tick(&frame(10, click), &cfg, &mut cmds);
        assert!(cmds.contains(&AppCommand::MouseButton {
            button: MouseBtn::Left,
            pressed: true
        }));
        assert!(!any_haptic(&cmds));
    }
}
