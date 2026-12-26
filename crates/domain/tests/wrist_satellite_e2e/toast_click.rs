use crate::common::satellite_support::{aim_at_overlay_uv, satellite_size_meters, uv_px};
use crate::rig::{Rig, right_haptic};
use domain::wrist::{WristToastList, hit_test_wrist_toast};
use domain::{
    AppCommand, HapticKind, MAX_WRIST_TOASTS, OverlayId, WristMediaHit, WristToast, WristToastHit,
};
use glam::Vec2;

#[test]
fn toast_raycast_click_dismiss_clear_and_misses() {
    let mut rig = Rig::with_toasts(3);
    let world = rig.settle(OverlayId::WristToast);
    let size = satellite_size_meters(OverlayId::WristToast, &rig.cfg);
    let aim = |x: f32, y: f32| aim_at_overlay_uv(world, size, uv_px(x, y, 424.0, 468.0));
    rig.tick(aim(382.0, 78.0));
    assert!(
        right_haptic(&rig.cmds, HapticKind::HoverTick)
            && rig.cmds.contains(&AppCommand::RedrawWristToast)
    );
    assert_eq!(
        rig.state.wrist.toast_hovered,
        Some(WristToastHit::DismissSlot(0))
    );
    assert_eq!(rig.state.wrist.toast_pressed, None);
    rig.tick(aim(382.0, 78.0));
    assert_eq!(
        rig.state.wrist.toast_hovered,
        Some(WristToastHit::DismissSlot(0))
    );
    assert_eq!(rig.state.wrist.toast_pressed, None);
    assert!(!right_haptic(&rig.cmds, HapticKind::HoverTick));
    let mut press = aim(382.0, 78.0);
    press.trigger_value = 1.0;
    rig.tick(press);
    assert_eq!(
        rig.state.wrist.toast_pressed,
        Some(WristToastHit::DismissSlot(0))
    );
    assert!(!right_haptic(&rig.cmds, HapticKind::HoverTick));
    let mut release = press;
    release.trigger_value = rig.cfg.input.trigger_release_threshold;
    rig.tick(release);
    assert_eq!(rig.state.wrist.toast_list.len(), 2);
    assert!(
        right_haptic(&rig.cmds, HapticKind::ButtonConfirm)
            && rig.cmds.contains(&AppCommand::RedrawWristToast)
    );
    assert!(!right_haptic(&rig.cmds, HapticKind::HoverTick));
    rig.tick(aim(200.0, 190.0));
    assert_eq!(rig.state.wrist.toast_hovered, None);
    assert!(!right_haptic(&rig.cmds, HapticKind::HoverTick));
    press.trigger_value = 1.0;
    rig.tick(press);
    assert_eq!(
        rig.state.wrist.toast_pressed,
        Some(WristToastHit::DismissSlot(0))
    );
    let mut nan = press;
    nan.trigger_value = f32::NAN;
    rig.tick(nan);
    assert_eq!(rig.state.wrist.toast_pressed, None);
    assert_eq!(rig.state.wrist.toast_list.len(), 2);
    press.trigger_value = 1.0;
    rig.tick(press);
    let mut moved = aim(346.0, 22.0);
    moved.trigger_value = rig.cfg.input.trigger_release_threshold;
    rig.tick(moved);
    assert_eq!(rig.state.wrist.toast_list.len(), 2);
    assert!(!right_haptic(&rig.cmds, HapticKind::ButtonConfirm));
    let mut card = aim(120.0, 120.0);
    card.trigger_value = 1.0;
    rig.tick(card);
    card.trigger_value = rig.cfg.input.trigger_release_threshold;
    rig.tick(card);
    assert_eq!(rig.state.wrist.toast_list.len(), 2);
    assert!(!right_haptic(&rig.cmds, HapticKind::ButtonConfirm));
    let mut clear = aim(346.0, 22.0);
    clear.trigger_value = 1.0;
    rig.tick(clear);
    clear.trigger_value = rig.cfg.input.trigger_release_threshold;
    rig.tick(clear);
    assert_eq!(rig.state.wrist.toast_list.len(), 0);
    assert!(right_haptic(&rig.cmds, HapticKind::ButtonConfirm));
    rig.state
        .wrist
        .push_toast(WristToast::notice("again"), rig.now);
    rig.state
        .wrist
        .push_toast(WristToast::notice("again"), rig.now);
    rig.tick(aim(200.0, 190.0));
    assert_ne!(rig.state.wrist.hovered_surface, Some(OverlayId::WristToast));
    rig.tick(aim(200.0, 404.0));
    assert_ne!(rig.state.wrist.hovered_surface, Some(OverlayId::WristToast));
}

#[test]
fn cross_surface_hover_clears_media_and_toast_with_redraw() {
    let mut rig = Rig::new();
    rig.state.wrist.media_open = true;
    rig.state.wrist.battery_open = true;
    rig.state.wrist.push_toast(WristToast::notice("cross"), 100);
    let [media_w, _, toast_w] = rig.settle_all();
    rig.tick(rig.aim_media(media_w, uv_px(347.0, 44.0, 512.0, 116.0)));
    assert_eq!(rig.state.wrist.media_hovered, Some(WristMediaHit::Prev));
    rig.tick(rig.wrist_aim(Vec2::new(0.5, 0.5)));
    assert_eq!(
        (rig.state.wrist.media_hovered, rig.state.wrist.media_pressed),
        (None, None)
    );
    assert!(rig.cmds.contains(&AppCommand::RedrawWristMedia));
    rig.tick(rig.aim_toast(toast_w, uv_px(382.0, 78.0, 424.0, 468.0)));
    assert_eq!(
        rig.state.wrist.toast_hovered,
        Some(WristToastHit::DismissSlot(0))
    );
    rig.tick(rig.wrist_aim(Vec2::new(0.5, 0.5)));
    assert_eq!(
        (rig.state.wrist.toast_hovered, rig.state.wrist.toast_pressed),
        (None, None)
    );
    assert!(rig.cmds.contains(&AppCommand::RedrawWristToast));
}

#[test]
fn toast_list_visible_counts_scrolled_dismiss_and_hit_boundaries() {
    let mut list = WristToastList::new();
    assert_eq!(list.visible_count(), 0);
    for expected in [1_usize, 2, 3, 3, 3] {
        list.push(WristToast::notice("x"));
        assert_eq!(list.visible_count(), expected);
    }
    for (i, id) in [5_u32, 4, 3, 2, 1].iter().enumerate() {
        assert_eq!(list.entry_at(i).expect("entry").id, *id);
    }
    assert!(list.scroll_by(2));
    assert_eq!((list.scroll_row(), list.len()), (2, 5));
    assert!(list.dismiss_visible_slot(1));
    assert_eq!((list.scroll_row(), list.len()), (1, 4));
    for (i, id) in [5_u32, 4, 3, 1].iter().enumerate() {
        assert_eq!(list.entry_at(i).expect("entry").id, *id);
    }
    assert!(list.dismiss_visible_slot(0));
    assert_eq!((list.scroll_row(), list.len()), (0, 3));
    for (i, id) in [5_u32, 3, 1].iter().enumerate() {
        assert_eq!(list.entry_at(i).expect("entry").id, *id);
    }
    assert_eq!(
        hit_test_wrist_toast(uv_px(382.0, 99.5, 424.0, 468.0), 1),
        Some(WristToastHit::DismissSlot(0))
    );
    for py in [100.0_f32, 100.5] {
        assert_eq!(
            hit_test_wrist_toast(uv_px(382.0, py, 424.0, 468.0), 1),
            Some(WristToastHit::Card(0)),
            "py={py}"
        );
    }
}

#[test]
fn toast_list_full_dismiss_shifts_and_clears_tail() {
    let mut list = WristToastList::new();
    for _ in 0..MAX_WRIST_TOASTS {
        list.push(WristToast::notice("x"));
    }
    assert_eq!(list.len(), MAX_WRIST_TOASTS);
    assert!(list.dismiss_visible_slot(0));
    assert_eq!(list.len(), MAX_WRIST_TOASTS - 1);
    assert!(list.entry_at(MAX_WRIST_TOASTS - 1).is_none());
    for i in 0..MAX_WRIST_TOASTS - 1 {
        let expected_id = (MAX_WRIST_TOASTS - 1 - i) as u32;
        assert_eq!(list.entry_at(i).expect("entry").id, expected_id);
    }
}
