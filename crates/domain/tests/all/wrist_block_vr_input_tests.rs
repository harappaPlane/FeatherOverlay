use crate::common::settings_support::{
    aim_at_settings, category_center_uv, find_settings_hit, open_settings_rig, settings_tick,
    tap_settings,
};
use domain::settings::{
    SettingId, SettingsCategory, SettingsHitTarget, apply_setting_toggle, max_scroll_offset,
};
use domain::{AppCommand, AppConfig};

fn save_count(cmds: &[AppCommand]) -> usize {
    cmds.iter()
        .filter(|c| **c == AppCommand::SaveConfigAsync)
        .count()
}

#[test]
fn apply_setting_toggle_block_vr_input_in_both_directions() {
    let mut cfg = AppConfig::default();
    assert!(!cfg.input.block_vr_input);

    let flags = apply_setting_toggle(SettingId::InputBlockVrInput, &mut cfg);
    assert!(flags.changed);
    assert!(cfg.input.block_vr_input);
    assert_eq!(cfg.validate(), Ok(()));

    let flags = apply_setting_toggle(SettingId::InputBlockVrInput, &mut cfg);
    assert!(flags.changed);
    assert!(!cfg.input.block_vr_input);
    assert_eq!(cfg.validate(), Ok(()));
}

#[test]
fn settings_block_vr_input_toggle_saves_once_on_release() {
    let (cfg, mut state, mut cmds, left, mut t) = open_settings_rig();
    tap_settings(
        &mut state,
        &cfg,
        left,
        &mut t,
        &mut cmds,
        category_center_uv(SettingsCategory::Input),
    );
    assert_eq!(state.settings.active_category, SettingsCategory::Input);
    assert!(!state.effective_config().input.block_vr_input);
    state.settings.scroll_offset = max_scroll_offset(
        SettingsCategory::Input,
        state.settings.theme_count,
        state.monitor_layout.monitors.len(),
        state.settings.blocked_apps_count,
        &state.config,
    );

    let uv = find_settings_hit(
        &state.settings,
        &state.config,
        state.monitor_layout.monitors.len(),
        |hit| hit == SettingsHitTarget::Toggle(SettingId::InputBlockVrInput),
    )
    .expect("block_vr_input toggle");
    let mut right = aim_at_settings(&state, uv);
    let mut saves = 0usize;

    // Press and hold across multiple 90Hz ticks: no toggle or save until release.
    right.trigger_value = 0.9;
    for _ in 0..3_u64 {
        settings_tick(&mut state, &cfg, &mut cmds, left, right, &mut t);
        saves += save_count(&cmds);
        assert!(!state.effective_config().input.block_vr_input);
    }
    assert_eq!(saves, 0, "must not save before trigger release");

    // Release toggles false -> true and emits SaveConfigAsync exactly once.
    right.trigger_value = 0.0;
    settings_tick(&mut state, &cfg, &mut cmds, left, right, &mut t);
    saves += save_count(&cmds);
    assert!(state.effective_config().input.block_vr_input);
    assert_eq!(saves, 1);

    // Held release must not re-fire.
    for _ in 0..2_u64 {
        settings_tick(&mut state, &cfg, &mut cmds, left, right, &mut t);
        saves += save_count(&cmds);
        assert!(state.effective_config().input.block_vr_input);
    }
    assert_eq!(saves, 1);

    // Second tap toggles true -> false and saves exactly once more.
    right.trigger_value = 0.9;
    settings_tick(&mut state, &cfg, &mut cmds, left, right, &mut t);
    saves += save_count(&cmds);
    right.trigger_value = 0.0;
    settings_tick(&mut state, &cfg, &mut cmds, left, right, &mut t);
    saves += save_count(&cmds);
    assert!(!state.effective_config().input.block_vr_input);
    assert_eq!(saves, 2, "second release must save exactly once");
    assert!(state.settings.visible);
}
