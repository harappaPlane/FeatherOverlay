use crate::common::settings_support::{
    aim_at_settings, close_button_uv, open_settings_rig, settings_tick,
};
use domain::AppConfig;
use domain::settings::{
    ALL_SETTINGS_CATEGORIES, ControlKind, SETTINGS_CONTENT_WIDTH, SETTINGS_CONTENT_X,
    SettingGroupKind, SettingId, SettingsHitTarget, apply_setting_slider, category_groups,
    monitor_grid_metrics, monitor_tile_rect, setting_control_kind, theme_tile_rect,
};

fn all_slider_ids() -> Vec<SettingId> {
    let mut sliders = Vec::new();
    for cat in ALL_SETTINGS_CATEGORIES {
        let mut found_in_cat = 0usize;
        for group in category_groups(cat) {
            let SettingGroupKind::Settings(ids) = group.kind else {
                continue;
            };
            for &id in ids {
                if matches!(setting_control_kind(id), ControlKind::Slider { .. }) {
                    sliders.push(id);
                    found_in_cat += 1;
                }
            }
        }
        assert!(
            found_in_cat > 0,
            "category {cat:?} must expose at least one slider"
        );
    }
    assert!(
        sliders.len() >= 30,
        "expected all sliders across categories, found {}",
        sliders.len()
    );
    sliders
}

#[test]
fn every_slider_min_and_max_keeps_settings_closable_at_trigger_0_95() {
    let sliders = all_slider_ids();
    let mut changed_cases = 0usize;
    for id in sliders.iter().copied() {
        for ratio in [0.0_f32, 1.0_f32] {
            let (_, mut state, mut cmds, left, mut t) = open_settings_rig();
            let cfg = AppConfig::default();
            state.config = cfg;
            assert!(state.settings.visible);
            assert!(state.config.validate().is_ok());

            let flags = apply_setting_slider(id, ratio, &mut state.config);
            if flags.changed {
                changed_cases += 1;
            }
            assert!(
                state.config.validate().is_ok(),
                "invalid config after {id:?} at ratio {ratio}: {:?}",
                state.config
            );

            let mut right = aim_at_settings(&state, close_button_uv());
            right.trigger_value = 0.95;
            settings_tick(&mut state, &cfg, &mut cmds, left, right, &mut t);
            right.trigger_value = 0.95;
            settings_tick(&mut state, &cfg, &mut cmds, left, right, &mut t);
            assert!(
                state.settings.visible,
                "slider {id:?} at ratio {ratio} closed on press without release"
            );
            assert_eq!(
                state.settings.pressed,
                Some(SettingsHitTarget::CloseButton),
                "slider {id:?} at ratio {ratio} did not register close press at 0.95"
            );

            right.trigger_value = 0.0;
            settings_tick(&mut state, &cfg, &mut cmds, left, right, &mut t);
            assert!(
                !state.settings.visible,
                "slider {id:?} at ratio {ratio} blocked closing at trigger 0.95 \
                 (press={}, release={})",
                state.config.input.trigger_press_threshold,
                state.config.input.trigger_release_threshold
            );
        }
    }
    assert!(
        changed_cases >= sliders.len(),
        "slider applications must actually fire: only {changed_cases} changed"
    );
}

#[test]
fn theme_and_monitor_tiles_have_20px_card_inner_padding() {
    let min_x = SETTINGS_CONTENT_X + 20.0;
    let max_x = SETTINGS_CONTENT_X + SETTINGS_CONTENT_WIDTH - 20.0;
    assert!((min_x - 272.0).abs() < 1e-4, "min_x={min_x}");
    assert!((max_x - 976.0).abs() < 1e-4, "max_x={max_x}");

    for idx in 0..6 {
        let rect = theme_tile_rect(idx, 100.0);
        assert!(
            rect.x >= min_x - 1e-4 && rect.x + rect.w <= max_x + 1e-4,
            "theme tile {idx} out of padded bounds: {rect:?}"
        );
        if idx % 3 == 0 {
            assert!((rect.x - min_x).abs() < 1e-4, "theme {idx}: {rect:?}");
        }
        if idx % 3 == 2 {
            assert!(
                (rect.x + rect.w - max_x).abs() < 1e-4,
                "theme {idx}: {rect:?}"
            );
        }
    }

    for count in 1..=8 {
        let (cols, _) = monitor_grid_metrics(count);
        for idx in 0..count {
            let rect = monitor_tile_rect(idx, count, 100.0);
            assert!(
                rect.x >= min_x - 1e-4 && rect.x + rect.w <= max_x + 1e-4,
                "monitor tile {idx}/{count} out of padded bounds: {rect:?}"
            );
            if idx % cols == 0 {
                assert!(
                    (rect.x - min_x).abs() < 1e-4,
                    "monitor {idx}/{count} col 0: {rect:?}"
                );
            }
            if idx % cols == cols - 1 {
                assert!(
                    (rect.x + rect.w - max_x).abs() < 1e-4,
                    "monitor {idx}/{count} last col: {rect:?}"
                );
            }
        }
    }
}
