use crate::common::satellite_support::uv_px;
use crate::rig::Rig;
use domain::wrist::WristState;
use domain::{AppCommand, DeviceBattery, MAX_TRACKED_DEVICES, OverlayId};
use glam::Vec2;

#[test]
fn toast_scroll_e2e_clamps_and_resets_accumulator_guards() {
    let mut rig = Rig::with_toasts(5);
    let world = rig.settle(OverlayId::WristToast);
    let base = rig.aim_toast(world, uv_px(120.0, 120.0, 424.0, 468.0));
    rig.tick(base);
    assert_eq!(rig.state.wrist.hovered_surface, Some(OverlayId::WristToast));
    assert_eq!(rig.state.wrist.toast_list.max_scroll(), 2);
    let mut saw_redraw = false;
    for expected in [0_usize, 1, 2, 2, 2] {
        let mut c = base;
        c.stick = Vec2::new(0.0, -1.0);
        rig.tick_dt(c, 0.2);
        assert_eq!(rig.state.wrist.toast_list.scroll_row(), expected);
        saw_redraw |= rig.cmds.contains(&AppCommand::RedrawWristToast);
    }
    assert!(saw_redraw);
    saw_redraw = false;
    let mut prev = 2_usize;
    let mut saw_zero = false;
    for _ in 0..10 {
        let mut c = base;
        c.stick = Vec2::new(0.0, 1.0);
        rig.tick_dt(c, 0.2);
        let row = rig.state.wrist.toast_list.scroll_row();
        assert!(
            row <= prev,
            "row increased while scrolling back {prev}->{row}"
        );
        prev = row;
        saw_zero |= row == 0;
        saw_redraw |= rig.cmds.contains(&AppCommand::RedrawWristToast);
    }
    assert_eq!(prev, 0);
    assert!(saw_zero && saw_redraw);
    rig.state.wrist.toast_scroll_accum = 0.75;
    let mut dead = base;
    dead.stick = Vec2::new(0.0, 0.05);
    assert!(dead.stick.y <= rig.cfg.input.stick_deadzone);
    rig.tick_dt(dead, 0.2);
    assert_eq!(rig.state.wrist.toast_scroll_accum, 0.0);
    assert_eq!(rig.state.wrist.toast_list.scroll_row(), 0);
    for (stick_y, dt) in [(f32::NAN, 0.2_f32), (1.0, 0.0)] {
        rig.state.wrist.toast_scroll_accum = 0.6;
        let mut c = base;
        c.stick = Vec2::new(0.0, stick_y);
        rig.tick_dt(c, dt);
        assert_eq!(rig.state.wrist.toast_scroll_accum, 0.0);
        assert_eq!(rig.state.wrist.toast_list.scroll_row(), 0);
    }
    let mut finite_stick = base;
    finite_stick.stick = Vec2::new(0.0, -1.0);
    rig.state.wrist.toast_scroll_accum = 0.6;
    rig.tick_dt(finite_stick, f32::NAN);
    assert_eq!(rig.state.wrist.toast_scroll_accum, 0.0);
    assert_eq!(rig.state.wrist.toast_list.scroll_row(), 0);
}

#[test]
fn battery_scroll_e2e_advances_redraws_and_clamps() {
    let mut rig = Rig::with_toasts(0);
    let world = rig.settle_battery();
    let mut bats = [DeviceBattery::default(); MAX_TRACKED_DEVICES];
    for b in &mut bats[..12] {
        b.present = true;
        b.level = 0.5;
    }
    rig.batteries = bats;
    let base = rig.aim_battery(world, uv_px(212.0, 212.0, 424.0, 424.0));
    rig.tick(base);
    assert_eq!(rig.state.wrist.present_battery_count(), 12);
    assert_eq!(rig.state.wrist.battery_max_scroll_row(), 3);
    assert_eq!(
        rig.state.wrist.hovered_surface,
        Some(OverlayId::WristBattery)
    );
    let mut saw_redraw = false;
    let mut prev = 0_usize;
    for _ in 0..6 {
        let mut c = base;
        c.stick = Vec2::new(0.0, -1.0);
        rig.tick_dt(c, 0.2);
        let row = rig.state.wrist.battery_scroll_row;
        assert!(row >= prev && row <= prev + 1, "battery row jumped");
        prev = row;
        saw_redraw |= rig.cmds.contains(&AppCommand::RedrawWristBattery);
    }
    assert_eq!(prev, 3);
    assert!(saw_redraw);
    for _ in 0..4 {
        let mut c = base;
        c.stick = Vec2::new(0.0, -1.0);
        rig.tick_dt(c, 0.2);
        assert_eq!(rig.state.wrist.battery_scroll_row, 3);
    }
    saw_redraw = false;
    for _ in 0..12 {
        let mut c = base;
        c.stick = Vec2::new(0.0, 1.0);
        rig.tick_dt(c, 0.2);
        let row = rig.state.wrist.battery_scroll_row;
        assert!(row <= prev, "battery row increased back {prev}->{row}");
        prev = row;
        saw_redraw |= rig.cmds.contains(&AppCommand::RedrawWristBattery);
    }
    assert_eq!(prev, 0);
    assert!(saw_redraw);
    for _ in 0..2 {
        let mut c = base;
        c.stick = Vec2::new(0.0, 1.0);
        rig.tick_dt(c, 0.2);
        assert_eq!(rig.state.wrist.battery_scroll_row, 0);
    }
}

#[test]
fn wrist_state_battery_helpers_and_on_became_visible() {
    let with_present = |n: usize| {
        let mut bats = [DeviceBattery::default(); MAX_TRACKED_DEVICES];
        for b in bats.iter_mut().take(n) {
            b.present = true;
        }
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
    wrist.last_batteries = with_present(12);
    wrist.battery_scroll_row = 3;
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
fn scroll_action_hand_none_on_wrist_and_media_hover() {
    let mut rig = Rig::new();
    let on_wrist = rig.wrist_aim(Vec2::new(0.5, 0.5));
    rig.tick(on_wrist);
    assert_eq!(rig.state.wrist.hovered_surface, Some(OverlayId::Wrist));
    assert_eq!(rig.state.scroll_action_hand(), None);
    let media_w = rig.settle_media();
    let on_media = rig.aim_media(media_w, uv_px(347.0, 44.0, 512.0, 116.0));
    rig.tick(on_media);
    assert_eq!(rig.state.wrist.hovered_surface, Some(OverlayId::WristMedia));
    assert_eq!(rig.state.scroll_action_hand(), None);
}
