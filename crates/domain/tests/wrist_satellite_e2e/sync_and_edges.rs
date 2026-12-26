use crate::common::satellite_support::{aim_at_overlay_uv, satellite_size_meters, uv_px};
use crate::common::{ray_missing_all, wrist_cfg_zero_offset};
use crate::rig::{Rig, SATELLITE_TARGETS, anim, has_visible};
use domain::wrist::{
    SATELLITE_ANIM_DURATION_SECS, hit_test_wrist, satellite_world_transform, wrist_world_transform,
};
use domain::{AppCommand, OverlayId, WRIST_ASPECT_RATIO, WristButtonAction, WristToast, WristView};
use glam::Vec2;

#[test]
fn external_config_reload_toggles_media_player_visible() {
    let mut cfg = wrist_cfg_zero_offset();
    cfg.wrist.media_player_visible = false;
    let mut rig = Rig::with_cfg(cfg);
    rig.tick(ray_missing_all());
    assert!(rig.state.wrist.visible && !rig.state.wrist.media_open);
    rig.cfg.wrist.media_player_visible = true;
    rig.tick(ray_missing_all());
    assert!(rig.state.wrist.media_open && rig.cmds.contains(&AppCommand::RedrawWristMedia));
    assert!(has_visible(&rig.cmds, OverlayId::WristMedia, true));
    rig.cfg.wrist.media_player_visible = false;
    let mut hidden = false;
    for _ in 0..20 {
        rig.tick(ray_missing_all());
        hidden |= has_visible(&rig.cmds, OverlayId::WristMedia, false);
    }
    assert!(!rig.state.wrist.media_open && hidden);
}

#[test]
fn adjust_diagonal_sign_and_quick_settings_clicks() {
    let mut rig = Rig::new();
    rig.tick(ray_missing_all());
    rig.state.wrist.toggle_quick_settings();
    assert_eq!(rig.state.wrist.view, WristView::QuickSettings);
    let minus = uv_px(276.0, 228.0, 512.0, 544.0);
    let plus = uv_px(456.0, 228.0, 512.0, 544.0);
    assert_eq!(
        hit_test_wrist(minus, WristView::QuickSettings),
        Some(WristButtonAction::AdjustDiagonal(-1))
    );
    let world = wrist_world_transform(rig.left.pose, &rig.cfg.wrist);
    let width = rig.cfg.wrist.width_meters;
    let size = (width, width / WRIST_ASPECT_RATIO);
    let tap = |rig: &mut Rig, uv: Vec2| {
        let mut right = aim_at_overlay_uv(world, size, uv);
        right.trigger_value = 0.9;
        rig.tick(right);
        right.trigger_value = 0.0;
        rig.tick(right);
    };
    let before = rig.state.config.display.diagonal_meters;
    tap(&mut rig, minus);
    let after_minus = rig.state.config.display.diagonal_meters;
    assert!(after_minus < before, "before={before} after={after_minus}");
    tap(&mut rig, plus);
    assert!(rig.state.config.display.diagonal_meters > after_minus);
}

#[test]
fn satellite_anim_step_boundaries_and_alpha_emission() {
    let mut open = anim(0.0, true, false, -1.0);
    let first = open.step(SATELLITE_ANIM_DURATION_SECS);
    assert!(
        first.show_overlay
            && first.transform_changed
            && open.progress == 1.0
            && first.emit_alpha == Some(1.0)
    );
    for _ in 0..3 {
        let step = open.step(0.011);
        assert!(
            step.emit_alpha.is_none()
                && !step.show_overlay
                && !step.hide_overlay
                && !step.transform_changed
        );
    }
    let mut tiny = anim(0.95, true, true, 0.0);
    tiny.last_alpha_sent = tiny.eased();
    let step = tiny.step(0.001);
    assert!(tiny.progress < 1.0 && tiny.last_alpha_sent < 1.0 && step.emit_alpha.is_none());
    let mut finish = anim(0.99, true, true, 0.9995);
    let step = finish.step(0.011);
    assert!(finish.progress == 1.0 && step.emit_alpha == Some(1.0));
    let mut close = anim(0.01, false, true, 0.0005);
    let step = close.step(0.011);
    assert!(
        close.progress == 0.0
            && step.emit_alpha == Some(0.0)
            && step.hide_overlay
            && !close.overlay_visible
    );
    let mut mid = anim(0.2, true, true, 0.0);
    mid.last_alpha_sent = mid.eased();
    let step = mid.step(0.03);
    let alpha = mid.eased();
    assert!(!step.show_overlay && alpha > 0.0 && alpha < 1.0 && step.emit_alpha.is_some());
    let mut instant = anim(0.0, true, false, -1.0);
    let step = instant.step(0.0);
    assert!(step.show_overlay && step.transform_changed);
}

#[test]
fn satellite_width_emits_only_when_changed() {
    let mut rig = Rig::new();
    rig.state.wrist.media_open = true;
    rig.settle(OverlayId::WristMedia);
    rig.tick(ray_missing_all());
    assert!(!rig.cmds.iter().any(|c| matches!(
        *c,
        AppCommand::SetOverlayWidth {
            target: OverlayId::WristMedia,
            ..
        }
    )));
    rig.cfg.wrist.width_meters += 0.05;
    rig.tick(ray_missing_all());
    let expected = rig.cfg.wrist.width_meters;
    assert!(rig.cmds.iter().any(|c| matches!(
        *c,
        AppCommand::SetOverlayWidth {
            target: OverlayId::WristMedia,
            width_meters
        } if (width_meters - expected).abs() < 1e-6
    )));
}

#[test]
fn media_first_open_tick_uses_animated_transform_for_raycast() {
    let mut miss_rig = Rig::new();
    miss_rig.state.wrist.media_open = true;
    let wrist_w = wrist_world_transform(miss_rig.left.pose, &miss_rig.cfg.wrist);
    let width = miss_rig.cfg.wrist.width_meters;
    let size = satellite_size_meters(OverlayId::WristMedia, &miss_rig.cfg);
    let settled = satellite_world_transform(wrist_w, OverlayId::WristMedia, width, 1.0);
    let top_edge_uv = Vec2::new(0.5, 0.002 / size.1);
    miss_rig.tick_dt(aim_at_overlay_uv(settled, size, top_edge_uv), 0.005);
    assert_ne!(
        miss_rig.state.wrist.hovered_surface,
        Some(OverlayId::WristMedia)
    );
    let mut hit_rig = Rig::new();
    hit_rig.state.wrist.media_open = true;
    let progress = 0.005 / SATELLITE_ANIM_DURATION_SECS;
    let eased = 1.0 - (1.0 - progress).powi(3);
    let animated = satellite_world_transform(wrist_w, OverlayId::WristMedia, width, eased);
    hit_rig.tick_dt(
        aim_at_overlay_uv(animated, size, Vec2::new(0.5, 0.5)),
        0.005,
    );
    assert_eq!(
        hit_rig.state.wrist.hovered_surface,
        Some(OverlayId::WristMedia)
    );
}

#[test]
fn settled_satellites_do_not_reemit_show_visibility() {
    let mut rig = Rig::new();
    rig.state.wrist.media_open = true;
    rig.state.wrist.battery_open = true;
    let toast = WristToast::notice("settled");
    rig.state.wrist.push_toast(toast, 100);
    rig.settle_all();
    let w = &rig.state.wrist;
    assert!(
        w.media_anim.overlay_visible
            && w.battery_anim.overlay_visible
            && w.toast_anim.overlay_visible
    );
    assert_eq!(w.satellite_pending_show, [false; 3]);
    rig.tick(ray_missing_all());
    for target in SATELLITE_TARGETS {
        assert!(!rig.cmds.iter().any(|c| matches!(
            *c,
            AppCommand::SetOverlayVisible { target: t, .. } if t == target
        )));
    }
}
