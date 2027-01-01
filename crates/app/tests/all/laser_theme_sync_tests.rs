use app::{ThemeSyncDiff, UiBridge};
use domain::{Rgba8, ThemePalette, UiConfig};

fn palette(name: &str, ui: &UiConfig) -> ThemePalette {
    ThemePalette::builtin(name, ui).expect("builtin theme must resolve")
}

fn unchanged() -> ThemeSyncDiff {
    ThemeSyncDiff {
        ui_changed: false,
        laser_changed: false,
    }
}

fn ui_only() -> ThemeSyncDiff {
    ThemeSyncDiff {
        ui_changed: true,
        laser_changed: false,
    }
}

fn both() -> ThemeSyncDiff {
    ThemeSyncDiff {
        ui_changed: true,
        laser_changed: true,
    }
}

#[test]
fn ui_bridge_initial_laser_state_is_unpopulated() {
    let ui = UiConfig::default();
    let initial = palette("charcoal", &ui);
    let bridge = UiBridge::new(initial, 0);
    assert!(!bridge.has_laser_textures());
    assert_eq!(bridge.applied_laser_color(), None);
    assert!(bridge.laser_needs_retry());
    assert!(bridge.needs_rebuild());
    assert_eq!(ThemeSyncDiff::default(), unchanged());
}

#[test]
fn failed_laser_upload_retries_while_unsubmitted_across_slider_ticks() {
    let mut ui = UiConfig::default();
    let mut bridge = UiBridge::new(palette("charcoal", &ui), 0);
    bridge.mark_laser_upload_failed();
    assert_eq!(bridge.applied_laser_color(), None);
    assert!(bridge.laser_needs_retry());
    for step in 1..=10 {
        ui.panel_opacity = (1.0 - step as f32 * 0.05).max(0.30);
        ui.border_strength = 1.0 + step as f32 * 0.05;
        let next = palette("charcoal", &ui);
        let diff = bridge.sync_theme_diff(next, 0);
        assert_eq!(diff, ui_only(), "slider tick {step}");
        assert_eq!(bridge.applied_laser_color(), None, "slider tick {step}");
        assert!(!bridge.has_laser_textures(), "slider tick {step}");
        assert!(bridge.laser_needs_retry(), "slider tick {step}");
    }
}

#[test]
fn sync_theme_diff_reports_no_change_for_same_palette_and_generation() {
    let ui = UiConfig::default();
    let initial = palette("charcoal", &ui);
    let mut bridge = UiBridge::new(initial, 0);
    assert_eq!(bridge.sync_theme_diff(initial, 0), unchanged());
    assert_eq!(bridge.sync_theme_diff(initial, 0), unchanged());
}

#[test]
fn panel_opacity_slider_drag_changes_ui_only_across_ticks() {
    let mut ui = UiConfig::default();
    let mut bridge = UiBridge::new(palette("charcoal", &ui), 0);
    for step in 1..=14 {
        ui.panel_opacity = (1.0 - step as f32 * 0.05).max(0.30);
        let next = palette("charcoal", &ui);
        let diff = bridge.sync_theme_diff(next, 0);
        assert_eq!(diff, ui_only(), "panel_opacity step {step}");
    }
    assert!((ui.panel_opacity - 0.30).abs() < 1e-5);
}

#[test]
fn border_strength_and_reduce_transparency_toggles_change_ui_only() {
    let mut ui = UiConfig::default();
    let mut bridge = UiBridge::new(palette("charcoal", &ui), 0);
    for strength in [0.9_f32, 0.7, 0.5, 0.25, 0.0, 0.5, 1.0, 1.5, 2.0] {
        ui.border_strength = strength;
        let next = palette("charcoal", &ui);
        let diff = bridge.sync_theme_diff(next, 0);
        assert_eq!(diff, ui_only(), "border_strength {strength}");
    }
    for reduce in [true, false] {
        ui.reduce_transparency = reduce;
        let next = palette("charcoal", &ui);
        let diff = bridge.sync_theme_diff(next, 0);
        assert_eq!(diff, ui_only(), "reduce_transparency {reduce}");
    }
}

#[test]
fn generation_bump_with_identical_palette_changes_ui_only() {
    let ui = UiConfig::default();
    let initial = palette("charcoal", &ui);
    let mut bridge = UiBridge::new(initial, 0);
    assert_eq!(bridge.sync_theme_diff(initial, 1), ui_only());
    assert_eq!(bridge.sync_theme_diff(initial, 1), unchanged());
}

#[test]
fn theme_switch_cycle_changes_ui_and_laser_without_missed_ticks() {
    let ui = UiConfig::default();
    let charcoal = palette("charcoal", &ui);
    let mut bridge = UiBridge::new(charcoal, 0);
    let sequence = [
        ("midnight", 1_u64),
        ("paper", 2),
        ("stone", 3),
        ("charcoal", 4),
    ];
    for (name, generation) in sequence {
        let next = palette(name, &ui);
        let diff = bridge.sync_theme_diff(next, generation);
        assert_eq!(diff, both(), "theme switch to {name} at gen {generation}");
    }
}

#[test]
fn same_generation_laser_change_changes_both_and_followup_is_unchanged() {
    let ui = UiConfig::default();
    let charcoal = palette("charcoal", &ui);
    let mut bridge = UiBridge::new(charcoal, 0);
    let mut changed = charcoal;
    changed.laser = Rgba8::new(0x11, 0xEE, 0x33, 0xFF);
    assert_ne!(changed.laser, charcoal.laser);
    assert_eq!(bridge.sync_theme_diff(changed, 0), both());
    assert_eq!(bridge.sync_theme_diff(changed, 0), unchanged());
}

#[test]
fn sync_theme_matches_ui_changed_from_sync_theme_diff() {
    let mut ui = UiConfig::default();
    let charcoal = palette("charcoal", &ui);
    let mut legacy = UiBridge::new(charcoal, 0);
    let mut diffed = UiBridge::new(charcoal, 0);
    ui.panel_opacity = 0.55;
    let dimmed = palette("charcoal", &ui);
    ui.panel_opacity = 1.0;
    let sequence = [
        (charcoal, 0_u64, false),
        (dimmed, 0, true),
        (dimmed, 1, true),
        (palette("midnight", &ui), 2, true),
        (palette("midnight", &ui), 2, false),
    ];
    for (next, generation, expected) in sequence {
        let via_bool = legacy.sync_theme(next, generation);
        let via_diff = diffed.sync_theme_diff(next, generation);
        assert_eq!(via_bool, expected, "sync_theme gen {generation}");
        assert_eq!(via_bool, via_diff.ui_changed, "agreement gen {generation}");
    }
}
