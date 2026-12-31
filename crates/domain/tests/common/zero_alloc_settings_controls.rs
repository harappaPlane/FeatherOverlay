use domain::settings::{SettingId, SettingsCategory, SettingsHitTarget, SettingsState};
use domain::{
    AppCommand, AppConfig, AppState, CommandBuffer, ControllerSample, InteractionMode,
    KeyboardSize, OverlayId, WallClockKey,
};

use super::ray_missing_all;
use super::settings_support::{
    aim_at_settings, category_center_uv, close_button_uv, find_settings_hit, find_slider_uvs,
};
use super::zero_alloc_settings::tap_settings_uv;
use super::zero_alloc_sim::{Fired, tick_at};

pub(super) fn run_keyboard_slider_and_close(
    cfg: &AppConfig,
    state: &mut AppState,
    cmds: &mut CommandBuffer,
    wrist_left: ControllerSample,
    now_ms: &mut u64,
    fired: &mut Fired,
) {
    let clock = WallClockKey::new(1, 1, 0, 0, 1);
    let mon_count = state.monitor_layout.monitors.len();

    // Keyboard category: size segment covers a layout/width side effect.
    let kb_uv = category_center_uv(SettingsCategory::Keyboard);
    tap_settings_uv(state, cfg, cmds, wrist_left, kb_uv, now_ms, clock);
    assert_eq!(state.settings.active_category, SettingsCategory::Keyboard);
    fired.settings_category_switched += 1;
    let size_uv = find_settings_hit(&state.settings, &state.config, mon_count, |hit| {
        hit == SettingsHitTarget::Segment(SettingId::KeyboardSize, 2)
    })
    .expect("keyboard size segment");
    let mut saved = false;
    let mut layout_emitted = false;
    for trig in [0.9_f32, 0.0] {
        let mut c = aim_at_settings(state, size_uv);
        c.trigger_value = trig;
        tick_at(state, cfg, cmds, wrist_left, c, now_ms, clock, None);
        saved |= cmds.contains(&AppCommand::SaveConfigAsync);
        layout_emitted |= cmds.iter().any(|c| {
            matches!(c, AppCommand::SetKeyboardLayout { size, .. } if *size == KeyboardSize::FullSize)
        });
    }
    assert!(saved && layout_emitted);
    assert_eq!(state.config.keyboard.size, KeyboardSize::FullSize);
    fired.cycle_keyboard_size += 1;
    fired.base[9] += 1;

    // Slider drag previews live with no save until trigger release.
    let (left_uv, right_uv) = find_slider_uvs(
        &state.settings,
        &state.config,
        mon_count,
        SettingId::KeyboardWidthMeters,
    );
    let mut hold = aim_at_settings(state, right_uv);
    hold.trigger_value = 0.9;
    tick_at(state, cfg, cmds, wrist_left, hold, now_ms, clock, None);
    assert_eq!(
        state.settings.active_slider,
        Some(SettingId::KeyboardWidthMeters)
    );
    assert!(matches!(
        state.mode,
        InteractionMode::SettingsInteracting {
            dragging_slider: Some(SettingId::KeyboardWidthMeters),
            ..
        }
    ));
    assert!(!cmds.contains(&AppCommand::SaveConfigAsync));
    let width_press = state.config.keyboard.width_meters;
    let mut drag = aim_at_settings(state, left_uv);
    drag.trigger_value = 0.9;
    tick_at(state, cfg, cmds, wrist_left, drag, now_ms, clock, None);
    assert!(!cmds.contains(&AppCommand::SaveConfigAsync));
    assert!((state.config.keyboard.width_meters - width_press).abs() > 1e-5);
    tick_at(state, cfg, cmds, wrist_left, drag, now_ms, clock, None);
    assert!(!cmds.contains(&AppCommand::SaveConfigAsync));
    drag.trigger_value = 0.0;
    tick_at(state, cfg, cmds, wrist_left, drag, now_ms, clock, None);
    let saves = cmds
        .iter()
        .filter(|c| **c == AppCommand::SaveConfigAsync)
        .count();
    assert_eq!(saves, 1);
    assert_eq!(state.settings.active_slider, None);
    fired.settings_slider_dragged += 1;
    fired.base[9] += 1;

    // Close via the ornament close button.
    let close_uv = close_button_uv();
    let mut closed = false;
    for trig in [0.9_f32, 0.0] {
        let mut c = aim_at_settings(state, close_uv);
        c.trigger_value = trig;
        tick_at(state, cfg, cmds, wrist_left, c, now_ms, clock, None);
        closed |= cmds.contains(&AppCommand::SetOverlayVisible {
            target: OverlayId::Settings,
            visible: false,
        });
    }
    assert!(!state.settings.visible && closed);
    fired.settings_closed += 1;

    tick_at(
        state,
        cfg,
        cmds,
        wrist_left,
        ray_missing_all(),
        now_ms,
        clock,
        None,
    );
    state.config = *cfg;
    state.settings = SettingsState::default();
}
