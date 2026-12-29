use domain::DesktopBarAction::{DeleteWindow, MonitorSwitch, SetFps, ToggleLock, ToggleSettings};
use domain::{
    AppConfig, BAR_DELETE_BUTTON_PX, BAR_LOCK_BUTTON_PX, BAR_POPOVER_CARD_PX,
    BAR_SETTINGS_BUTTON_PX, BAR_UPPER_HEIGHT_PX, BAR_UPPER_PLATE_PX, BAR4_DELETE_BUTTON_PX,
    BAR4_LOCK_BUTTON_PX, BAR4_MONITOR_BUTTON_PX, BAR4_SETTINGS_BUTTON_PX, BAR4_UPPER_PLATE_PX,
    ConfigError, DESKTOP_BAR_TEX_HEIGHT, DESKTOP_BAR_TEX_WIDTH, OPACITY_SLIDER_HIT_PX,
    OPACITY_SLIDER_TRACK_PX, bar_button_px_rect, bar_button_px_rect_for, fps_chip_px_rect,
    hit_test_desktop_bar, is_desktop_bar_opaque_uv, upper_plate_px_rect,
};
use glam::Vec2;

fn px_uv(x: f32, y: f32) -> Vec2 {
    Vec2::new(
        x / DESKTOP_BAR_TEX_WIDTH as f32,
        y / DESKTOP_BAR_TEX_HEIGHT as f32,
    )
}

#[test]
fn radial_input_config_defaults_and_range_validation() {
    let cfg = AppConfig::default();
    assert_eq!(cfg.input.radial_hold_ms, 280);
    assert_eq!(cfg.input.radial_deadzone_px, 56);
    assert_eq!(cfg.validate(), Ok(()));

    for (hold, dz) in [(100, 20), (280, 56), (1000, 120)] {
        let mut c = AppConfig::default();
        c.input.radial_hold_ms = hold;
        c.input.radial_deadzone_px = dz;
        assert_eq!(c.validate(), Ok(()), "hold={hold}, dz={dz}");
    }

    for hold in [0, 99, 1001, u64::MAX] {
        let mut c = AppConfig::default();
        c.input.radial_hold_ms = hold;
        assert!(
            matches!(c.validate(), Err(ConfigError::OutOfRange { .. })),
            "hold={hold}"
        );
    }

    for dz in [0, 19, 121, u32::MAX] {
        let mut c = AppConfig::default();
        c.input.radial_deadzone_px = dz;
        assert!(
            matches!(c.validate(), Err(ConfigError::OutOfRange { .. })),
            "dz={dz}"
        );
    }
}

#[test]
fn bar_layout_constants_and_button_rects_switch_by_monitor_count() {
    assert_eq!((DESKTOP_BAR_TEX_WIDTH, DESKTOP_BAR_TEX_HEIGHT), (640, 480));
    assert_eq!(BAR_UPPER_HEIGHT_PX, 96);
    assert_eq!(BAR_UPPER_PLATE_PX, (176, 8, 288, 80));
    assert_eq!(BAR_LOCK_BUTTON_PX, (188, 12, 80, 72));
    assert_eq!(BAR_SETTINGS_BUTTON_PX, (280, 12, 80, 72));
    assert_eq!(BAR_DELETE_BUTTON_PX, (372, 12, 80, 72));

    assert_eq!(BAR4_UPPER_PLATE_PX, (130, 8, 380, 80));
    assert_eq!(BAR4_LOCK_BUTTON_PX, (142, 12, 80, 72));
    assert_eq!(BAR4_MONITOR_BUTTON_PX, (234, 12, 80, 72));
    assert_eq!(BAR4_SETTINGS_BUTTON_PX, (326, 12, 80, 72));
    assert_eq!(BAR4_DELETE_BUTTON_PX, (418, 12, 80, 72));

    for count in [0_usize, 1] {
        assert_eq!(upper_plate_px_rect(count), BAR_UPPER_PLATE_PX);
        assert_eq!(
            bar_button_px_rect_for(ToggleLock, count),
            Some(BAR_LOCK_BUTTON_PX)
        );
        assert_eq!(bar_button_px_rect_for(MonitorSwitch, count), None);
        assert_eq!(
            bar_button_px_rect_for(ToggleSettings, count),
            Some(BAR_SETTINGS_BUTTON_PX)
        );
        assert_eq!(
            bar_button_px_rect_for(DeleteWindow, count),
            Some(BAR_DELETE_BUTTON_PX)
        );
    }

    assert_eq!(bar_button_px_rect(ToggleLock), Some(BAR_LOCK_BUTTON_PX));
    assert_eq!(bar_button_px_rect(MonitorSwitch), None);
    assert_eq!(
        bar_button_px_rect(ToggleSettings),
        Some(BAR_SETTINGS_BUTTON_PX)
    );
    assert_eq!(bar_button_px_rect(DeleteWindow), Some(BAR_DELETE_BUTTON_PX));

    for count in [2_usize, 4, 8] {
        assert_eq!(upper_plate_px_rect(count), BAR4_UPPER_PLATE_PX);
        assert_eq!(
            bar_button_px_rect_for(ToggleLock, count),
            Some(BAR4_LOCK_BUTTON_PX)
        );
        assert_eq!(
            bar_button_px_rect_for(MonitorSwitch, count),
            Some(BAR4_MONITOR_BUTTON_PX)
        );
        assert_eq!(
            bar_button_px_rect_for(ToggleSettings, count),
            Some(BAR4_SETTINGS_BUTTON_PX)
        );
        assert_eq!(
            bar_button_px_rect_for(DeleteWindow, count),
            Some(BAR4_DELETE_BUTTON_PX)
        );
    }
}

#[test]
fn slimmed_popover_rects_and_opacity_masks_match_spec() {
    assert_eq!(BAR_POPOVER_CARD_PX, (16, 104, 608, 200));
    assert_eq!(OPACITY_SLIDER_HIT_PX, (32, 236, 576, 60));
    assert_eq!(OPACITY_SLIDER_TRACK_PX, (44, 260, 552, 12));
    assert_eq!(fps_chip_px_rect(0), Some((32, 144, 184, 60)));
    assert_eq!(fps_chip_px_rect(1), Some((228, 144, 184, 60)));
    assert_eq!(fps_chip_px_rect(2), Some((424, 144, 184, 60)));
    assert_eq!(fps_chip_px_rect(3), None);

    // Side wing present only on 4-button layout (x = 150 inside 130..510, outside 176..464).
    let wing = px_uv(150.0, 44.0);
    assert!(!is_desktop_bar_opaque_uv(wing, false, 1));
    assert!(is_desktop_bar_opaque_uv(wing, false, 2));
    assert!(!is_desktop_bar_opaque_uv(px_uv(50.0, 44.0), false, 2));

    // Popover card interior is opaque only when open; slimmed lower region is transparent.
    let card_mid = px_uv(320.0, 200.0);
    let old_lower = px_uv(320.0, 360.0);
    assert!(!is_desktop_bar_opaque_uv(card_mid, false, 2));
    assert!(is_desktop_bar_opaque_uv(card_mid, true, 2));
    assert!(!is_desktop_bar_opaque_uv(old_lower, true, 2));

    // Non-finite or out-of-range UVs are never opaque.
    for bad in [
        Vec2::new(f32::NAN, 0.1),
        Vec2::new(0.5, f32::INFINITY),
        Vec2::new(-0.01, 0.1),
        Vec2::new(1.01, 0.1),
    ] {
        assert!(!is_desktop_bar_opaque_uv(bad, true, 2));
    }
}

#[test]
fn hit_test_handles_layout_switch_and_lock_disabling_monitor_and_settings() {
    let lock1 = px_uv(228.0, 48.0);
    let mon4 = px_uv(274.0, 48.0);
    let set4 = px_uv(366.0, 48.0);
    let del4 = px_uv(458.0, 48.0);

    // On 1-monitor layout, x=228 hits Lock; on 2-monitor layout it's in the gap.
    assert_eq!(
        hit_test_desktop_bar(lock1, false, false, 1),
        Some(ToggleLock)
    );
    assert_eq!(hit_test_desktop_bar(lock1, false, false, 2), None);

    // On 2-monitor layout, MonitorSwitch and Settings are disabled while locked.
    assert_eq!(
        hit_test_desktop_bar(mon4, false, false, 2),
        Some(MonitorSwitch)
    );
    assert_eq!(hit_test_desktop_bar(mon4, true, false, 2), None);
    assert_eq!(
        hit_test_desktop_bar(set4, false, false, 2),
        Some(ToggleSettings)
    );
    assert_eq!(hit_test_desktop_bar(set4, true, true, 2), None);
    assert_eq!(
        hit_test_desktop_bar(del4, true, true, 2),
        Some(DeleteWindow)
    );

    // Slimmed popover FPS chip hits at new coordinates.
    assert_eq!(
        hit_test_desktop_bar(px_uv(124.0, 174.0), false, true, 2),
        Some(SetFps(30))
    );
    assert_eq!(
        hit_test_desktop_bar(px_uv(320.0, 174.0), false, true, 2),
        Some(SetFps(60))
    );
    assert_eq!(
        hit_test_desktop_bar(px_uv(516.0, 174.0), false, true, 2),
        Some(SetFps(90))
    );
}
