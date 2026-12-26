mod common;

#[rustfmt::skip]
mod tests {
use crate::common::satellite_support::{aim_at_overlay_uv, satellite_size_meters, settle_satellite, uv_px};
use crate::common::{single_monitor, wrist_cfg_zero_offset, wrist_frame, wrist_left_facing_hmd};
use domain::{AppCommand, AppConfig, AppState, CommandBuffer, ControllerSample, DeviceBattery, Hand, HapticKind, MAX_TRACKED_DEVICES, OverlayId, WristToast, WristToastHit, new_command_buffer};
use glam::{Affine3A, Vec2};

struct Rig { cfg: AppConfig, state: AppState, cmds: CommandBuffer, left: ControllerSample, now: u64, batteries: [DeviceBattery; MAX_TRACKED_DEVICES] }
impl Rig {
    fn new(toasts: usize) -> Self {
        let cfg = wrist_cfg_zero_offset();
        let mut state = AppState::new(cfg, single_monitor());
        for _ in 0..toasts { state.wrist.push_toast(WristToast::notice("toast"), 100); }
        Self { cfg, state, cmds: new_command_buffer(), left: wrist_left_facing_hmd(), now: 100, batteries: [DeviceBattery::default(); MAX_TRACKED_DEVICES] }
    }
    fn tick_dt(&mut self, right: ControllerSample, dt: f32) {
        self.now += 11;
        let mut input = wrist_frame(self.now, self.left, right);
        input.dt_secs = dt;
        input.batteries = self.batteries;
        self.state.tick(&input, &self.cfg, &mut self.cmds);
    }
    fn tick(&mut self, right: ControllerSample) { self.tick_dt(right, 1.0 / 90.0); }
    fn settle(&mut self, target: OverlayId) -> Affine3A {
        let mut world = None;
        settle_satellite(&mut self.state, &self.cfg, self.left, &mut self.now, &mut self.cmds, target, &mut world);
        world.expect("satellite world")
    }
}
fn has_haptic(cmds: &[AppCommand], kind: HapticKind) -> bool { cmds.contains(&AppCommand::TriggerHaptic { hand: Hand::Right, kind }) }

#[test]
fn toast_raycast_click_dismiss_clear_and_misses() {
    let mut rig = Rig::new(3);
    let world = rig.settle(OverlayId::WristToast);
    let size = satellite_size_meters(OverlayId::WristToast, &rig.cfg);
    let aim = |x: f32, y: f32| aim_at_overlay_uv(world, size, uv_px(x, y, 424.0, 468.0));
    rig.tick(aim(382.0, 78.0));
    assert!(has_haptic(&rig.cmds, HapticKind::HoverTick) && rig.cmds.contains(&AppCommand::RedrawWristToast));
    assert_eq!(rig.state.wrist.toast_hovered, Some(WristToastHit::DismissSlot(0)));
    let mut press = aim(382.0, 78.0);
    press.trigger_value = 1.0;
    rig.tick(press);
    assert_eq!(rig.state.wrist.toast_pressed, Some(WristToastHit::DismissSlot(0)));
    let mut release = press;
    release.trigger_value = rig.cfg.input.trigger_release_threshold;
    rig.tick(release);
    assert_eq!(rig.state.wrist.toast_list.len(), 2);
    assert!(has_haptic(&rig.cmds, HapticKind::ButtonConfirm) && rig.cmds.contains(&AppCommand::RedrawWristToast));
    press.trigger_value = 1.0;
    rig.tick(press);
    assert_eq!(rig.state.wrist.toast_pressed, Some(WristToastHit::DismissSlot(0)));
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
    assert!(!has_haptic(&rig.cmds, HapticKind::ButtonConfirm));
    let mut card = aim(120.0, 120.0);
    card.trigger_value = 1.0;
    rig.tick(card);
    card.trigger_value = rig.cfg.input.trigger_release_threshold;
    rig.tick(card);
    assert_eq!(rig.state.wrist.toast_list.len(), 2);
    assert!(!has_haptic(&rig.cmds, HapticKind::ButtonConfirm));
    let mut clear = aim(346.0, 22.0);
    clear.trigger_value = 1.0;
    rig.tick(clear);
    clear.trigger_value = rig.cfg.input.trigger_release_threshold;
    rig.tick(clear);
    assert_eq!(rig.state.wrist.toast_list.len(), 0);
    assert!(has_haptic(&rig.cmds, HapticKind::ButtonConfirm));
    rig.state.wrist.push_toast(WristToast::notice("again"), rig.now);
    rig.state.wrist.push_toast(WristToast::notice("again"), rig.now);
    rig.tick(aim(200.0, 190.0));
    assert_ne!(rig.state.wrist.hovered_surface, Some(OverlayId::WristToast));
    rig.tick(aim(200.0, 404.0));
    assert_ne!(rig.state.wrist.hovered_surface, Some(OverlayId::WristToast));
}

#[test]
fn toast_scroll_e2e_clamps_and_resets_accumulator_guards() {
    let mut rig = Rig::new(5);
    let world = rig.settle(OverlayId::WristToast);
    let size = satellite_size_meters(OverlayId::WristToast, &rig.cfg);
    let base = aim_at_overlay_uv(world, size, uv_px(120.0, 120.0, 424.0, 468.0));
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
        assert!(row <= prev, "row increased while scrolling back {prev}->{row}");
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
}

#[test]
fn battery_scroll_e2e_advances_redraws_and_clamps() {
    let mut rig = Rig::new(0);
    rig.state.wrist.battery_open = true;
    let world = rig.settle(OverlayId::WristBattery);
    let mut bats = [DeviceBattery::default(); MAX_TRACKED_DEVICES];
    for b in &mut bats[..12] { b.present = true; b.level = 0.5; }
    rig.batteries = bats;
    let base = aim_at_overlay_uv(world, satellite_size_meters(OverlayId::WristBattery, &rig.cfg), uv_px(212.0, 212.0, 424.0, 424.0));
    rig.tick(base);
    assert_eq!(rig.state.wrist.present_battery_count(), 12);
    assert_eq!(rig.state.wrist.battery_max_scroll_row(), 3);
    assert_eq!(rig.state.wrist.hovered_surface, Some(OverlayId::WristBattery));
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
}
