use domain::settings::{
    SETTINGS_CLOSE_HIT_RECT, SETTINGS_GRAB_HIT_RECT, SETTINGS_TEX_HEIGHT, SETTINGS_TEX_WIDTH,
    SettingId, SettingsCategory, SettingsHitTarget, SettingsState, hit_test_settings,
    sidebar_category_rect,
};
use domain::{
    AppCommand, AppConfig, AppState, CommandBuffer, ControllerSample, WristButtonAction,
    new_command_buffer,
};
use glam::{Affine3A, Vec2, Vec3};

use super::{
    ray_missing_all, single_monitor, tap_wrist_button, wrist_cfg_zero_offset, wrist_frame,
    wrist_left_facing_hmd,
};

pub fn tabs_uv_px(px: f32, py: f32) -> Vec2 {
    Vec2::new(
        px / SETTINGS_TEX_WIDTH as f32,
        py / SETTINGS_TEX_HEIGHT as f32,
    )
}

pub fn close_button_uv() -> Vec2 {
    let (x, y, w, h) = SETTINGS_CLOSE_HIT_RECT;
    tabs_uv_px(x as f32 + w as f32 * 0.5, y as f32 + h as f32 * 0.5)
}

pub fn grab_bar_uv() -> Vec2 {
    let (x, y, w, h) = SETTINGS_GRAB_HIT_RECT;
    tabs_uv_px(x as f32 + w as f32 * 0.5, y as f32 + h as f32 * 0.5)
}

pub fn category_center_uv(cat: SettingsCategory) -> Vec2 {
    let rect = sidebar_category_rect(cat);
    tabs_uv_px(rect.x + rect.w * 0.5, rect.y + rect.h * 0.5)
}

pub fn aim_at_settings(state: &AppState, uv: Vec2) -> ControllerSample {
    let w = state.settings.width_meters;
    let h = w * SETTINGS_TEX_HEIGHT as f32 / SETTINGS_TEX_WIDTH as f32;
    let (_, rot, _) = state.settings.pose.to_scale_rotation_translation();
    let local = Vec3::new((uv.x - 0.5) * w, (0.5 - uv.y) * h, 0.3);
    let pos = state.settings.pose.transform_point3(local);
    ControllerSample {
        valid: true,
        pose: Affine3A::from_rotation_translation(rot, pos),
        ..Default::default()
    }
}

pub fn settings_tick(
    state: &mut AppState,
    cfg: &AppConfig,
    cmds: &mut CommandBuffer,
    left: ControllerSample,
    right: ControllerSample,
    t: &mut u64,
) {
    *t += 11;
    state.tick(&wrist_frame(*t, left, right), cfg, cmds);
}

pub fn tap_settings(
    state: &mut AppState,
    cfg: &AppConfig,
    left: ControllerSample,
    t: &mut u64,
    cmds: &mut CommandBuffer,
    uv: Vec2,
) -> Vec<AppCommand> {
    let mut recorded = Vec::new();
    let mut right = aim_at_settings(state, uv);
    for trig in [0.9_f32, 0.0] {
        right.trigger_value = trig;
        settings_tick(state, cfg, cmds, left, right, t);
        recorded.extend_from_slice(cmds);
    }
    recorded
}

pub fn open_settings_rig() -> (AppConfig, AppState, CommandBuffer, ControllerSample, u64) {
    let cfg = wrist_cfg_zero_offset();
    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
    let left = wrist_left_facing_hmd();
    let mut t = 100_u64;
    state.tick(&wrist_frame(t, left, ray_missing_all()), &cfg, &mut cmds);
    tap_wrist_button(
        &mut state,
        &cfg,
        left,
        WristButtonAction::ToggleSettings,
        &mut t,
        &mut cmds,
    );
    assert!(
        state.is_settings_panel_visible(),
        "settings panel must be open"
    );
    (cfg, state, cmds, left, t)
}

pub fn find_settings_hit<F>(
    state: &SettingsState,
    cfg: &AppConfig,
    monitor_count: usize,
    mut predicate: F,
) -> Option<Vec2>
where
    F: FnMut(SettingsHitTarget) -> bool,
{
    let (mut min_x, mut max_x) = (f32::INFINITY, f32::NEG_INFINITY);
    let (mut min_y, mut max_y) = (f32::INFINITY, f32::NEG_INFINITY);
    let mut py = 88.0_f32;
    while py < 656.0 {
        let mut px = 232.0_f32;
        while px < 1020.0 {
            let uv = tabs_uv_px(px, py);
            if let Some(hit) = hit_test_settings(uv, state, monitor_count, cfg)
                && predicate(hit)
            {
                min_x = min_x.min(px);
                max_x = max_x.max(px);
                min_y = min_y.min(py);
                max_y = max_y.max(py);
            }
            px += 4.0;
        }
        py += 4.0;
    }
    min_x
        .is_finite()
        .then(|| tabs_uv_px((min_x + max_x) * 0.5, (min_y + max_y) * 0.5))
}

pub fn find_slider_uvs(
    state: &SettingsState,
    cfg: &AppConfig,
    monitor_count: usize,
    id: SettingId,
) -> (Vec2, Vec2) {
    let mut min_x = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut row_y = 0.0_f32;
    let mut py = 88.0_f32;
    while py < 656.0 {
        let mut px = 232.0_f32;
        while px < 1020.0 {
            let uv = tabs_uv_px(px, py);
            if hit_test_settings(uv, state, monitor_count, cfg)
                == Some(SettingsHitTarget::Slider(id))
            {
                min_x = min_x.min(px);
                max_x = max_x.max(px);
                row_y = py;
            }
            px += 4.0;
        }
        py += 4.0;
    }
    assert!(
        min_x.is_finite() && max_x > min_x,
        "slider {id:?} not found"
    );
    (tabs_uv_px(min_x, row_y), tabs_uv_px(max_x, row_y))
}
