use domain::settings::{SettingId, SettingsCategory, SettingsHitTarget};
use domain::{
    AppCommand, AppConfig, AppState, CommandBuffer, ControllerSample, Language, OverlayId,
    WallClockKey, WristButtonAction,
};
use glam::{Affine3A, Vec2};

use super::settings_support::{aim_at_settings, category_center_uv, find_settings_hit};
use super::zero_alloc_settings_controls::run_keyboard_slider_and_close;
use super::zero_alloc_sim::{Fired, tick_at};
use super::{aim_at_wrist_button, ray_missing_all};

pub(super) fn tap_settings_uv(
    state: &mut AppState,
    cfg: &AppConfig,
    cmds: &mut CommandBuffer,
    wrist_left: ControllerSample,
    uv: Vec2,
    now_ms: &mut u64,
    clock: WallClockKey,
) -> bool {
    let mut saved = false;
    for trig in [0.9_f32, 0.0] {
        let mut right = aim_at_settings(state, uv);
        right.trigger_value = trig;
        tick_at(state, cfg, cmds, wrist_left, right, now_ms, clock, None);
        saved |= cmds.contains(&AppCommand::SaveConfigAsync);
    }
    saved
}

#[allow(clippy::too_many_arguments)]
pub(super) fn run_settings_scenarios(
    cfg: &AppConfig,
    state: &mut AppState,
    cmds: &mut CommandBuffer,
    wrist_left: ControllerSample,
    wrist_world: Affine3A,
    now_ms: &mut u64,
    fired: &mut Fired,
) {
    let clock = WallClockKey::new(1, 1, 0, 0, 1);
    let mon_count = state.monitor_layout.monitors.len();

    // Open the settings panel from the wrist gear.
    let mut shown = false;
    let mut redrawn = false;
    for trig in [0.9_f32, 0.0] {
        let mut c = aim_at_wrist_button(wrist_world, cfg, WristButtonAction::ToggleSettings);
        c.trigger_value = trig;
        tick_at(state, cfg, cmds, wrist_left, c, now_ms, clock, None);
        shown |= cmds.contains(&AppCommand::SetOverlayVisible {
            target: OverlayId::Settings,
            visible: true,
        });
        redrawn |= cmds.contains(&AppCommand::RedrawSettings);
    }
    if !shown || !redrawn {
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
        shown |= cmds.contains(&AppCommand::SetOverlayVisible {
            target: OverlayId::Settings,
            visible: true,
        });
        redrawn |= cmds.contains(&AppCommand::RedrawSettings);
    }
    assert!(state.settings.visible && state.is_settings_panel_visible());
    assert!(shown && redrawn, "settings open must show and redraw");
    fired.settings_opened += 1;
    fired.base[8] += 1;

    // Hover and switch to Display category; switching resets scroll and redraws.
    let display_uv = category_center_uv(SettingsCategory::Display);
    let hover = aim_at_settings(state, display_uv);
    tick_at(state, cfg, cmds, wrist_left, hover, now_ms, clock, None);
    assert_eq!(
        state.settings.hovered,
        Some(SettingsHitTarget::Category(SettingsCategory::Display))
    );
    fired.settings_hovered += 1;
    state.settings.scroll_offset = 12.0;
    let mut category_redrawn = false;
    for trig in [0.9_f32, 0.0] {
        let mut c = aim_at_settings(state, display_uv);
        c.trigger_value = trig;
        tick_at(state, cfg, cmds, wrist_left, c, now_ms, clock, None);
        category_redrawn |= cmds.contains(&AppCommand::RedrawSettings);
    }
    assert_eq!(state.settings.active_category, SettingsCategory::Display);
    assert_eq!(state.settings.scroll_offset, 0.0);
    assert!(category_redrawn);
    fired.settings_category_switched += 1;

    let ui_uv = category_center_uv(SettingsCategory::Ui);
    tap_settings_uv(state, cfg, cmds, wrist_left, ui_uv, now_ms, clock);
    assert_eq!(state.settings.active_category, SettingsCategory::Ui);
    fired.settings_category_switched += 1;

    // Theme selection.
    let theme_uv = find_settings_hit(&state.settings, &state.config, mon_count, |hit| {
        matches!(hit, SettingsHitTarget::ThemeTile(0))
    })
    .expect("theme tile 0");
    let mut selected = false;
    for trig in [0.9_f32, 0.0] {
        let mut c = aim_at_settings(state, theme_uv);
        c.trigger_value = trig;
        tick_at(state, cfg, cmds, wrist_left, c, now_ms, clock, None);
        selected |= cmds
            .iter()
            .any(|c| matches!(c, AppCommand::SelectTheme { index } if *index == 0));
    }
    assert!(selected, "select theme command was not emitted");
    fired.settings_theme_selected += 1;
    fired.cycle_theme += 1;

    // Reduce transparency toggle: saves once and fires the side effect.
    let reduce_uv = find_settings_hit(&state.settings, &state.config, mon_count, |hit| {
        hit == SettingsHitTarget::Toggle(SettingId::UiReduceTransparency)
    })
    .expect("reduce transparency toggle");
    let before_reduce = state.config.ui.reduce_transparency;
    assert!(tap_settings_uv(
        state, cfg, cmds, wrist_left, reduce_uv, now_ms, clock
    ));
    assert_ne!(state.config.ui.reduce_transparency, before_reduce);
    fired.reduce_transparency += 1;
    fired.settings_toggled += 1;
    fired.base[9] += 1;

    // Language segment (UiLanguage 0=Ja, 1=En).
    let lang_uv = find_settings_hit(&state.settings, &state.config, mon_count, |hit| {
        hit == SettingsHitTarget::Segment(SettingId::UiLanguage, 1)
    })
    .expect("language segment");
    assert!(tap_settings_uv(
        state, cfg, cmds, wrist_left, lang_uv, now_ms, clock
    ));
    assert_eq!(state.config.ui.language, Language::En);
    fired.toggle_language += 1;
    fired.base[9] += 1;

    run_keyboard_slider_and_close(cfg, state, cmds, wrist_left, now_ms, fired);
}
