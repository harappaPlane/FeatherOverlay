mod common;

#[rustfmt::skip]
mod tests {
use crate::common::satellite_support::{aim_at_overlay_uv, satellite_size_meters, settle_satellite, uv_px};
use crate::common::{ray_missing_all, single_monitor, wrist_cfg_zero_offset, wrist_frame, wrist_left_facing_hmd};
use domain::wrist::{SATELLITE_ANIM_DURATION_SECS, SatelliteAnim, WristState, WristToastList, hit_test_wrist, hit_test_wrist_toast, wrist_world_transform};
use domain::{AppCommand, AppConfig, AppState, CommandBuffer, ControllerSample, DeviceBattery, MAX_TRACKED_DEVICES, MediaTickState, OverlayId, WRIST_ASPECT_RATIO, WristButtonAction, WristToast, WristToastHit, WristView, new_command_buffer};
use glam::Vec2;

fn tick_media(state: &mut AppState, cfg: &AppConfig, cmds: &mut CommandBuffer, now: &mut u64, left: ControllerSample, media: MediaTickState) {
    *now += 11;
    let mut input = wrist_frame(*now, left, ray_missing_all());
    input.media = media;
    state.tick(&input, cfg, cmds);
}
fn wrist_size(cfg: &AppConfig) -> (f32, f32) { let w = cfg.wrist.width_meters; (w, w / WRIST_ASPECT_RATIO) }

#[test]
fn scroll_action_hand_none_on_wrist_and_media_hover() {
    let cfg = wrist_cfg_zero_offset();
    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
    let left = wrist_left_facing_hmd();
    let mut now = 100_u64;
    let world = wrist_world_transform(left.pose, &cfg.wrist);
    let on_wrist = aim_at_overlay_uv(world, wrist_size(&cfg), Vec2::new(0.5, 0.5));
    now += 11;
    state.tick(&wrist_frame(now, left, on_wrist), &cfg, &mut cmds);
    assert_eq!(state.wrist.hovered_surface, Some(OverlayId::Wrist));
    assert_eq!(state.scroll_action_hand(), None);
    state.wrist.media_open = true;
    let mut media_world = None;
    settle_satellite(&mut state, &cfg, left, &mut now, &mut cmds, OverlayId::WristMedia, &mut media_world);
    let media_w = media_world.expect("media world");
    let on_media = aim_at_overlay_uv(media_w, satellite_size_meters(OverlayId::WristMedia, &cfg), uv_px(347.0, 44.0, 512.0, 116.0));
    now += 11;
    state.tick(&wrist_frame(now, left, on_media), &cfg, &mut cmds);
    assert_eq!(state.wrist.hovered_surface, Some(OverlayId::WristMedia));
    assert_eq!(state.scroll_action_hand(), None);
}

#[test]
fn external_config_reload_toggles_media_player_visible() {
    let mut cfg = wrist_cfg_zero_offset();
    cfg.wrist.media_player_visible = false;
    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
    let left = wrist_left_facing_hmd();
    let mut now = 100_u64;
    state.tick(&wrist_frame(now, left, ray_missing_all()), &cfg, &mut cmds);
    assert!(state.wrist.visible && !state.wrist.media_open);
    cfg.wrist.media_player_visible = true;
    now += 11;
    state.tick(&wrist_frame(now, left, ray_missing_all()), &cfg, &mut cmds);
    assert!(state.wrist.media_open);
    assert!(cmds.contains(&AppCommand::RedrawWristMedia));
    assert!(cmds.contains(&AppCommand::SetOverlayVisible { target: OverlayId::WristMedia, visible: true }));
    cfg.wrist.media_player_visible = false;
    let mut hidden = false;
    for _ in 0..20 {
        now += 11;
        state.tick(&wrist_frame(now, left, ray_missing_all()), &cfg, &mut cmds);
        hidden |= cmds.contains(&AppCommand::SetOverlayVisible { target: OverlayId::WristMedia, visible: false });
    }
    assert!(!state.wrist.media_open && hidden);
}

#[test]
fn track_media_state_single_field_changes_trigger_redraw() {
    let mut cfg = wrist_cfg_zero_offset();
    cfg.wrist.media_player_visible = true;
    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
    let left = wrist_left_facing_hmd();
    let mut now = 100_u64;
    let base = MediaTickState { generation: 1, has_session: true, is_playing: true, can_seek: true, position_secs: 10, duration_secs: 120 };
    for _ in 0..20 { tick_media(&mut state, &cfg, &mut cmds, &mut now, left, base); }
    assert!(state.wrist.media_anim.overlay_visible);
    state.wrist.media_seek_only_dirty = true;
    let paused = MediaTickState { is_playing: false, ..base };
    tick_media(&mut state, &cfg, &mut cmds, &mut now, left, paused);
    assert!(cmds.contains(&AppCommand::RedrawWristMedia) && !state.wrist.media_seek_only_dirty);
    let no_seek = MediaTickState { can_seek: false, ..paused };
    tick_media(&mut state, &cfg, &mut cmds, &mut now, left, no_seek);
    assert!(cmds.contains(&AppCommand::RedrawWristMedia));
    let longer = MediaTickState { duration_secs: 180, ..no_seek };
    tick_media(&mut state, &cfg, &mut cmds, &mut now, left, longer);
    assert!(cmds.contains(&AppCommand::RedrawWristMedia));
}

#[test]
fn adjust_diagonal_sign_and_quick_settings_clicks() {
    let cfg = wrist_cfg_zero_offset();
    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
    let left = wrist_left_facing_hmd();
    let mut now = 100_u64;
    state.tick(&wrist_frame(now, left, ray_missing_all()), &cfg, &mut cmds);
    state.wrist.toggle_quick_settings();
    assert_eq!(state.wrist.view, WristView::QuickSettings);
    let minus = uv_px(276.0, 228.0, 512.0, 544.0);
    let plus = uv_px(456.0, 228.0, 512.0, 544.0);
    assert_eq!(hit_test_wrist(minus, WristView::QuickSettings), Some(WristButtonAction::AdjustDiagonal(-1)));
    let world = wrist_world_transform(left.pose, &cfg.wrist);
    let size = wrist_size(&cfg);
    let tap = |state: &mut AppState, now: &mut u64, cmds: &mut CommandBuffer, uv: Vec2| {
        let mut right = aim_at_overlay_uv(world, size, uv);
        right.trigger_value = 0.9;
        *now += 11;
        state.tick(&wrist_frame(*now, left, right), &cfg, cmds);
        right.trigger_value = 0.0;
        *now += 11;
        state.tick(&wrist_frame(*now, left, right), &cfg, cmds);
    };
    let before = state.config.display.diagonal_meters;
    tap(&mut state, &mut now, &mut cmds, minus);
    let after_minus = state.config.display.diagonal_meters;
    assert!(after_minus < before, "before={before} after={after_minus}");
    tap(&mut state, &mut now, &mut cmds, plus);
    assert!(state.config.display.diagonal_meters > after_minus);
}

#[test]
fn toast_list_visible_counts_scrolled_dismiss_and_hit_boundaries() {
    let mut list = WristToastList::new();
    assert_eq!(list.visible_count(), 0);
    for expected in [1_usize, 2, 3, 3, 3] {
        list.push(WristToast::notice("x"));
        assert_eq!(list.visible_count(), expected);
    }
    for (i, id) in [5_u32, 4, 3, 2, 1].iter().enumerate() { assert_eq!(list.entry_at(i).expect("entry").id, *id); }
    assert!(list.scroll_by(2));
    assert_eq!((list.scroll_row(), list.len()), (2, 5));
    assert!(list.dismiss_visible_slot(1));
    assert_eq!((list.scroll_row(), list.len()), (1, 4));
    for (i, id) in [5_u32, 4, 3, 1].iter().enumerate() { assert_eq!(list.entry_at(i).expect("entry").id, *id); }
    assert!(list.dismiss_visible_slot(0));
    assert_eq!((list.scroll_row(), list.len()), (0, 3));
    for (i, id) in [5_u32, 3, 1].iter().enumerate() { assert_eq!(list.entry_at(i).expect("entry").id, *id); }
    assert_eq!(hit_test_wrist_toast(uv_px(382.0, 99.5, 424.0, 468.0), 1), Some(WristToastHit::DismissSlot(0)));
    for py in [100.0_f32, 100.5] {
        assert_eq!(hit_test_wrist_toast(uv_px(382.0, py, 424.0, 468.0), 1), Some(WristToastHit::Card(0)), "py={py}");
    }
}

#[test]
fn wrist_state_battery_helpers_and_on_became_visible() {
    let with_present = |n: usize| {
        let mut bats = [DeviceBattery::default(); MAX_TRACKED_DEVICES];
        for b in bats.iter_mut().take(n) { b.present = true; }
        bats
    };
    let mut wrist = WristState::default();
    for (n, expect) in [(0_usize, 0_usize), (1, 1), (8, 8), (12, 12)] {
        wrist.last_batteries = with_present(n);
        assert_eq!(wrist.present_battery_count(), expect);
    }
    for (n, expect) in [(0_usize, 0_usize), (6, 0), (7, 1), (8, 1), (9, 2), (16, 5)] {
        wrist.last_batteries = with_present(n);
        assert_eq!(wrist.battery_max_scroll_row(), expect, "n={n}");
    }
    wrist.last_batteries = with_present(12); wrist.battery_scroll_row = 3;
    wrist.clamp_battery_scroll();
    assert_eq!(wrist.battery_scroll_row, 3);
    wrist.last_batteries = with_present(4);
    wrist.clamp_battery_scroll();
    assert_eq!(wrist.battery_scroll_row, 0);
    wrist.dirty = false;
    wrist.on_became_visible(500);
    assert!(wrist.dirty);
}

#[test]
fn satellite_anim_step_boundaries_and_alpha_emission() {
    let mut open = SatelliteAnim { progress: 0.0, target_open: true, overlay_visible: false, last_alpha_sent: -1.0 };
    let first = open.step(SATELLITE_ANIM_DURATION_SECS);
    assert!(first.show_overlay && first.transform_changed && open.progress == 1.0 && first.emit_alpha == Some(1.0));
    for _ in 0..3 {
        let step = open.step(0.011);
        assert!(step.emit_alpha.is_none() && !step.show_overlay && !step.hide_overlay && !step.transform_changed);
    }
    let mut tiny = SatelliteAnim { progress: 0.95, target_open: true, overlay_visible: true, last_alpha_sent: 0.0 };
    tiny.last_alpha_sent = tiny.eased();
    let step = tiny.step(0.001);
    assert!(tiny.progress < 1.0 && tiny.last_alpha_sent < 1.0 && step.emit_alpha.is_none());
    let mut finish = SatelliteAnim { progress: 0.99, target_open: true, overlay_visible: true, last_alpha_sent: 0.9995 };
    let step = finish.step(0.011);
    assert!(finish.progress == 1.0 && step.emit_alpha == Some(1.0));
    let mut close = SatelliteAnim { progress: 0.01, target_open: false, overlay_visible: true, last_alpha_sent: 0.0005 };
    let step = close.step(0.011);
    assert!(close.progress == 0.0 && step.emit_alpha == Some(0.0) && step.hide_overlay && !close.overlay_visible);
}
}
