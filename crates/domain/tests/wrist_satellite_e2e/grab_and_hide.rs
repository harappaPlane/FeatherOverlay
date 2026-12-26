use crate::common::ray_missing_all;
use crate::common::satellite_support::{satellite_world_from_cmds, uv_px};
use crate::rig::{Rig, SATELLITE_TARGETS, has_visible};
use domain::wrist::wrist_world_transform;
use domain::{
    AppCommand, Hand, InteractionMode, OverlayId, WristButtonAction, WristMediaHit, WristToast,
    WristToastHit,
};
use glam::{Affine3A, Vec2, Vec3};

#[test]
fn wrist_grab_moves_all_visible_satellites_and_skips_hidden_battery() {
    let mut rig = Rig::new();
    rig.state.wrist.media_open = true;
    rig.state.wrist.battery_open = true;
    rig.state.wrist.push_toast(WristToast::notice("grab"), 100);
    let [media_w, battery_w, toast_w] = rig.settle_all();
    let wrist_w = wrist_world_transform(rig.left.pose, &rig.cfg.wrist);
    let mut right = rig.wrist_aim(Vec2::new(0.5, 0.5));
    right.grab_pressed = true;
    rig.tick(right);
    assert!(matches!(
        rig.state.mode,
        InteractionMode::Grabbing {
            hand: Hand::Right,
            target: OverlayId::Wrist,
            ..
        }
    ));
    right.pose = Affine3A::from_translation(Vec3::new(0.18, 0.05, 0.02)) * right.pose;
    rig.tick(right);
    for (target, old) in [
        (OverlayId::Wrist, wrist_w),
        (OverlayId::WristMedia, media_w),
        (OverlayId::WristBattery, battery_w),
        (OverlayId::WristToast, toast_w),
    ] {
        let new =
            satellite_world_from_cmds(&rig.cmds, target, rig.left.pose).expect("missing transform");
        assert!(
            (Vec3::from(new.translation) - Vec3::from(old.translation)).length() > 1e-4,
            "stale transform {target:?}"
        );
    }
    rig.state.wrist.battery_open = false;
    for _ in 0..20 {
        rig.tick(right);
    }
    assert!(!rig.state.wrist.battery_anim.overlay_visible);
    right.pose = Affine3A::from_translation(Vec3::new(-0.07, 0.04, 0.01)) * right.pose;
    rig.tick(right);
    for target in [
        OverlayId::Wrist,
        OverlayId::WristMedia,
        OverlayId::WristToast,
    ] {
        assert!(
            rig.cmds.iter().any(|c| matches!(
                *c,
                AppCommand::SetOverlayTransformTrackedDevice { target: t, .. } if t == target
            )),
            "missing {target:?}"
        );
    }
    assert!(!rig.cmds.iter().any(|c| matches!(
        *c,
        AppCommand::SetOverlayTransformTrackedDevice {
            target: OverlayId::WristBattery,
            ..
        }
    )));
}

#[test]
fn wrist_hidden_resets_satellites_and_clears_hover_press_and_accum() {
    let mut rig = Rig::new();
    rig.state.wrist.media_open = true;
    rig.state.wrist.battery_open = true;
    rig.state.wrist.push_toast(WristToast::notice("hide"), 100);
    let [media_w, _, _] = rig.settle_all();
    let mut right = rig.aim_media(media_w, uv_px(347.0, 44.0, 512.0, 116.0));
    right.trigger_value = 1.0;
    rig.tick(right);
    assert_eq!(rig.state.wrist.media_hovered, Some(WristMediaHit::Prev));
    assert_eq!(rig.state.wrist.media_pressed, Some(WristMediaHit::Prev));
    rig.state.wrist.toast_hovered = Some(WristToastHit::DismissSlot(0));
    rig.state.wrist.toast_pressed = Some(WristToastHit::DismissSlot(0));
    let btn = WristButtonAction::ToggleQuickSettings;
    rig.state.wrist.hovered_btn = Some(btn);
    rig.state.wrist.pressed_btn = Some(btn);
    rig.state.wrist.battery_scroll_accum = 0.4;
    rig.state.wrist.toast_scroll_accum = 0.6;
    rig.left.valid = false;
    rig.tick(ray_missing_all());
    for target in SATELLITE_TARGETS {
        assert!(has_visible(&rig.cmds, target, false));
    }
    let w = &rig.state.wrist;
    assert_eq!(
        (
            &w.media_hovered,
            &w.media_pressed,
            &w.toast_hovered,
            &w.toast_pressed
        ),
        (&None, &None, &None, &None)
    );
    assert_eq!(
        (&w.hovered_btn, &w.pressed_btn, &w.hovered_surface),
        (&None, &None, &None)
    );
    assert!(w.media_dirty && w.toast_dirty);
    assert_eq!((w.battery_scroll_accum, w.toast_scroll_accum), (0.0, 0.0));
}

#[test]
fn closing_media_only_clears_hover_when_hide_completes() {
    let mut rig = Rig::new();
    let media_w = rig.settle_media();
    let mut right = rig.aim_media(media_w, uv_px(347.0, 44.0, 512.0, 116.0));
    right.trigger_value = 1.0;
    rig.tick(right);
    assert_eq!(rig.state.wrist.media_hovered, Some(WristMediaHit::Prev));
    assert_eq!(rig.state.wrist.media_pressed, Some(WristMediaHit::Prev));
    rig.state.wrist.media_open = false;
    let mut guard = 0;
    while rig.state.wrist.media_anim.progress > 0.08 {
        rig.tick(ray_missing_all());
        guard += 1;
        assert!(guard < 20);
    }
    assert!(rig.state.wrist.media_anim.overlay_visible && rig.state.wrist.visible);
    rig.state.wrist.media_hovered = Some(WristMediaHit::Prev);
    rig.state.wrist.media_pressed = Some(WristMediaHit::Prev);
    rig.state.wrist.media_dirty = false;
    rig.tick(ray_missing_all());
    assert!(has_visible(&rig.cmds, OverlayId::WristMedia, false));
    assert_eq!(
        (rig.state.wrist.media_hovered, rig.state.wrist.media_pressed),
        (None, None)
    );
    assert!(rig.state.wrist.media_dirty);
}

#[test]
fn hidden_satellite_dirty_flags_do_not_emit_redraws() {
    let mut rig = Rig::new();
    rig.tick(ray_missing_all());
    let w = &rig.state.wrist;
    assert!(
        w.visible
            && !w.media_anim.overlay_visible
            && !w.battery_anim.overlay_visible
            && !w.toast_anim.overlay_visible
    );
    rig.state.wrist.media_dirty = true;
    rig.state.wrist.battery_dirty = true;
    rig.state.wrist.toast_dirty = true;
    rig.tick(ray_missing_all());
    for cmd in [
        AppCommand::RedrawWristMedia,
        AppCommand::RedrawWristBattery,
        AppCommand::RedrawWristToast,
    ] {
        assert!(!rig.cmds.contains(&cmd), "unexpected {cmd:?}");
    }
}
