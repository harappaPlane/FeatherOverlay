use crate::common;

use common::{
    aim_at_wrist_button, ray_missing_all, single_monitor, tap_wrist_button, wrist_cfg_zero_offset,
    wrist_frame, wrist_left_facing_hmd,
};
use domain::wrist::{apply_quick_setting, hit_test_wrist, wrist_world_transform};
use domain::{
    AppCommand, AppConfig, AppState, QUICK_SETTINGS_BUTTONS, QUICK_SETTINGS_ROW_COUNT,
    WRIST_EXPANDED_PLATE_RECT, WristButtonAction, WristView, button_px_rect, new_command_buffer,
};
use glam::Vec2;

fn center_uv(def: &domain::WristButtonDef) -> Vec2 {
    Vec2::new((def.u_min + def.u_max) * 0.5, (def.v_min + def.v_max) * 0.5)
}

#[test]
fn quick_settings_seven_row_layout_contains_block_vr_input_without_overlap() {
    assert_eq!(QUICK_SETTINGS_ROW_COUNT, 7);
    let (rx, ry, rw, rh) = WRIST_EXPANDED_PLATE_RECT;
    assert_eq!((rx, ry, rw, rh), (0, 0, 512, 528));
    assert_eq!(ry + rh, 528);

    let target = QUICK_SETTINGS_BUTTONS
        .iter()
        .find(|d| d.action == WristButtonAction::ToggleBlockVrInput)
        .expect("quick settings must include ToggleBlockVrInput");

    for (i, a) in QUICK_SETTINGS_BUTTONS.iter().enumerate() {
        let (x, y, w, h) = button_px_rect(a);
        assert!(
            x >= rx && y >= ry && x + w <= rx + rw && y + h <= ry + rh,
            "button {} outside expanded plate: ({x},{y},{w},{h})",
            a.label
        );
        assert_eq!(
            hit_test_wrist(center_uv(a), WristView::QuickSettings),
            Some(a.action),
            "center hit failed for {}",
            a.label
        );
        for b in QUICK_SETTINGS_BUTTONS.iter().skip(i + 1) {
            let (bx, by, bw, bh) = button_px_rect(b);
            let overlap = x < bx + bw && x + w > bx && y < by + bh && y + h > by;
            assert!(!overlap, "{} overlaps {}", a.label, b.label);
        }
    }

    assert_eq!(
        hit_test_wrist(center_uv(target), WristView::QuickSettings),
        Some(WristButtonAction::ToggleBlockVrInput)
    );
}

#[test]
fn apply_quick_setting_toggles_block_vr_input_in_both_directions() {
    let mut cfg = AppConfig::default();
    assert!(!cfg.input.block_vr_input);

    assert!(apply_quick_setting(
        WristButtonAction::ToggleBlockVrInput,
        &mut cfg
    ));
    assert!(cfg.input.block_vr_input);
    assert_eq!(cfg.validate(), Ok(()));

    assert!(apply_quick_setting(
        WristButtonAction::ToggleBlockVrInput,
        &mut cfg
    ));
    assert!(!cfg.input.block_vr_input);
    assert_eq!(cfg.validate(), Ok(()));
}

#[test]
fn wrist_click_toggles_block_vr_input_and_saves_once_per_release() {
    let cfg = wrist_cfg_zero_offset();
    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
    let left = wrist_left_facing_hmd();
    state.tick(&wrist_frame(100, left, ray_missing_all()), &cfg, &mut cmds);
    assert!(state.wrist.visible, "wrist must be visible before tapping");

    let mut t = 100_u64;
    tap_wrist_button(
        &mut state,
        &cfg,
        left,
        WristButtonAction::ToggleQuickSettings,
        &mut t,
        &mut cmds,
    );
    assert_eq!(state.wrist.view, WristView::QuickSettings);
    assert!(!state.effective_config().input.block_vr_input);

    let wrist_world = wrist_world_transform(left.pose, &cfg.wrist);
    let mut right = aim_at_wrist_button(
        wrist_world,
        &cfg,
        WristButtonAction::ToggleBlockVrInput,
        WristView::QuickSettings,
    );
    let mut save_count = 0usize;

    // Press and hold across multiple 90Hz ticks: no toggle or save until release.
    right.trigger_value = 0.9;
    for _ in 0..3_u64 {
        t += 11;
        state.tick(&wrist_frame(t, left, right), &cfg, &mut cmds);
        save_count += cmds
            .iter()
            .filter(|c| matches!(c, AppCommand::SaveConfigAsync))
            .count();
        assert!(!state.effective_config().input.block_vr_input);
    }
    assert_eq!(save_count, 0, "must not save before trigger release");

    // Release toggles false -> true and emits SaveConfigAsync exactly once.
    right.trigger_value = 0.0;
    t += 11;
    state.tick(&wrist_frame(t, left, right), &cfg, &mut cmds);
    save_count += cmds
        .iter()
        .filter(|c| matches!(c, AppCommand::SaveConfigAsync))
        .count();
    assert!(state.effective_config().input.block_vr_input);
    assert_eq!(save_count, 1);

    // Held release must not re-fire; second tap toggles true -> false and saves again.
    for _ in 0..2_u64 {
        t += 11;
        state.tick(&wrist_frame(t, left, right), &cfg, &mut cmds);
        save_count += cmds
            .iter()
            .filter(|c| matches!(c, AppCommand::SaveConfigAsync))
            .count();
        assert!(state.effective_config().input.block_vr_input);
    }
    assert_eq!(save_count, 1);

    right.trigger_value = 0.9;
    for _ in 0..2_u64 {
        t += 11;
        state.tick(&wrist_frame(t, left, right), &cfg, &mut cmds);
        save_count += cmds
            .iter()
            .filter(|c| matches!(c, AppCommand::SaveConfigAsync))
            .count();
        assert!(state.effective_config().input.block_vr_input);
    }
    right.trigger_value = 0.0;
    t += 11;
    state.tick(&wrist_frame(t, left, right), &cfg, &mut cmds);
    save_count += cmds
        .iter()
        .filter(|c| matches!(c, AppCommand::SaveConfigAsync))
        .count();
    assert!(!state.effective_config().input.block_vr_input);
    assert_eq!(save_count, 2, "second release must save exactly once");
}
