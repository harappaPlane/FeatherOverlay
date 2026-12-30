use crate::common;

use common::satellite_support::{
    aim_at_overlay_uv, satellite_size_meters, settle_satellite, uv_px,
};
use common::{
    ray_missing_all, single_monitor, wrist_cfg_zero_offset, wrist_frame, wrist_left_facing_hmd,
};
use domain::{
    AppCommand, AppConfig, AppState, CommandBuffer, ControllerSample, DeviceBattery, Hand,
    HapticKind, MAX_TRACKED_DEVICES, OverlayId, WristToast, new_command_buffer,
};
use glam::{Affine3A, Quat, Vec3};

const BAT_SIZE: f32 = 424.0;
const TOAST_W: f32 = 424.0;
const TOAST_H: f32 = 468.0;

struct SatRig {
    cfg: AppConfig,
    state: AppState,
    cmds: CommandBuffer,
    left: ControllerSample,
    world: Affine3A,
    target: OverlayId,
    now: u64,
    batteries: [DeviceBattery; MAX_TRACKED_DEVICES],
}

impl SatRig {
    fn new_battery(present_count: usize) -> Self {
        let mut cfg = wrist_cfg_zero_offset();
        cfg.input.grab_smoothing = 0.0;
        let mut state = AppState::new(cfg, single_monitor());
        state.wrist.battery_open = true;
        let mut batteries = [DeviceBattery::default(); MAX_TRACKED_DEVICES];
        for bat in batteries.iter_mut().take(present_count) {
            bat.present = true;
            bat.level = 0.5;
        }
        let mut cmds = new_command_buffer();
        let left = wrist_left_facing_hmd();
        let mut now = 100;
        let mut world = None;
        settle_satellite(
            &mut state,
            &cfg,
            left,
            &mut now,
            &mut cmds,
            OverlayId::WristBattery,
            &mut world,
        );
        Self {
            cfg,
            state,
            cmds,
            left,
            world: world.expect("battery world"),
            target: OverlayId::WristBattery,
            now,
            batteries,
        }
    }

    fn new_toast(toasts: usize) -> Self {
        let mut cfg = wrist_cfg_zero_offset();
        cfg.input.grab_smoothing = 0.0;
        let mut state = AppState::new(cfg, single_monitor());
        for _ in 0..toasts {
            state.wrist.push_toast(WristToast::notice("toast"), 100);
        }
        let mut cmds = new_command_buffer();
        let left = wrist_left_facing_hmd();
        let mut now = 100;
        let mut world = None;
        settle_satellite(
            &mut state,
            &cfg,
            left,
            &mut now,
            &mut cmds,
            OverlayId::WristToast,
            &mut world,
        );
        Self {
            cfg,
            state,
            cmds,
            left,
            world: world.expect("toast world"),
            target: OverlayId::WristToast,
            now,
            batteries: [DeviceBattery::default(); MAX_TRACKED_DEVICES],
        }
    }

    fn aim_px(&self, x: f32, y: f32, trigger: f32) -> ControllerSample {
        let (pw, ph) = match self.target {
            OverlayId::WristBattery => (BAT_SIZE, BAT_SIZE),
            _ => (TOAST_W, TOAST_H),
        };
        let size = satellite_size_meters(self.target, &self.cfg);
        let mut c = aim_at_overlay_uv(self.world, size, uv_px(x, y, pw, ph));
        c.trigger_value = trigger;
        c
    }

    fn tick(&mut self, right: ControllerSample) {
        self.now += 11;
        let mut input = wrist_frame(self.now, self.left, right);
        input.batteries = self.batteries;
        self.state.tick(&input, &self.cfg, &mut self.cmds);
    }

    fn has_hover_tick(&self) -> bool {
        self.cmds.contains(&AppCommand::TriggerHaptic {
            hand: Hand::Right,
            kind: HapticKind::HoverTick,
        })
    }
}

#[test]
fn battery_drag_scroll_direction_haptics_and_no_debt_clamp() {
    let mut rig = SatRig::new_battery(12);
    rig.tick(rig.aim_px(212.0, 260.0, 0.0));
    assert_eq!(rig.state.wrist.battery_max_scroll_row(), 3);

    rig.tick(rig.aim_px(212.0, 260.0, 1.0));
    let drag = rig.state.wrist.scroll_drag.expect("battery drag started");
    assert_eq!(drag.target, OverlayId::WristBattery);
    assert_eq!(drag.hand, Hand::Right);

    // Drag UP to max (3), then overshoot further.
    for y in [180.0_f32, 100.0, 20.0, -60.0, -220.0] {
        rig.tick(rig.aim_px(212.0, y, 1.0));
    }
    assert_eq!(rig.state.wrist.battery_scroll_row, 3);
    assert!(!rig.has_hover_tick());

    // Reverse one step: immediately moves to 2 with haptic and redraw.
    rig.tick(rig.aim_px(212.0, -140.0, 1.0));
    assert_eq!(rig.state.wrist.battery_scroll_row, 2);
    assert!(rig.has_hover_tick());
    assert!(rig.cmds.contains(&AppCommand::RedrawWristBattery));

    // Drag DOWN past 0, then reverse one step immediately to 1.
    for y in [20.0_f32, 180.0, 420.0] {
        rig.tick(rig.aim_px(212.0, y, 1.0));
    }
    assert_eq!(rig.state.wrist.battery_scroll_row, 0);
    assert!(!rig.has_hover_tick());
    rig.tick(rig.aim_px(212.0, 340.0, 1.0));
    assert_eq!(rig.state.wrist.battery_scroll_row, 1);
    assert!(rig.has_hover_tick());
}

#[test]
fn safety_clears_drag_on_tracking_loss_non_finite_hide_and_close() {
    // 1. Tracking loss clears drag.
    let mut rig = SatRig::new_toast(6);
    rig.tick(rig.aim_px(180.0, 260.0, 1.0));
    assert!(rig.state.wrist.scroll_drag.is_some());
    let mut lost = rig.aim_px(180.0, 260.0, 1.0);
    lost.valid = false;
    rig.tick(lost);
    assert_eq!(rig.state.wrist.scroll_drag, None);

    // 2. Non-finite trigger values (NaN / Inf) clear drag.
    for bad in [f32::NAN, f32::INFINITY] {
        rig.tick(rig.aim_px(180.0, 260.0, 0.0));
        rig.tick(rig.aim_px(180.0, 260.0, 1.0));
        assert!(rig.state.wrist.scroll_drag.is_some());
        rig.tick(rig.aim_px(180.0, 260.0, bad));
        assert_eq!(rig.state.wrist.scroll_drag, None, "bad trigger={bad}");
    }

    // 3. Wrist hidden (rotated away from HMD) clears drag.
    rig.tick(rig.aim_px(180.0, 260.0, 0.0));
    rig.tick(rig.aim_px(180.0, 260.0, 1.0));
    assert!(rig.state.wrist.scroll_drag.is_some());
    rig.left.pose = Affine3A::from_rotation_translation(
        Quat::from_rotation_y(std::f32::consts::PI),
        Vec3::NEG_Z,
    );
    rig.tick(rig.aim_px(180.0, 260.0, 1.0));
    assert!(!rig.state.wrist.visible);
    assert_eq!(rig.state.wrist.scroll_drag, None);

    // 4. Closing battery satellite clears battery scroll_drag.
    let mut bat = SatRig::new_battery(12);
    bat.tick(bat.aim_px(212.0, 260.0, 1.0));
    assert_eq!(
        bat.state.wrist.scroll_drag.map(|d| d.target),
        Some(OverlayId::WristBattery)
    );
    bat.state.wrist.battery_open = false;
    bat.tick(bat.aim_px(212.0, 260.0, 1.0));
    assert_eq!(bat.state.wrist.scroll_drag, None);
}

#[test]
fn card_tap_without_drag_clears_state_and_opposite_hand_cannot_steal() {
    let mut rig = SatRig::new_toast(6);
    rig.tick(rig.aim_px(180.0, 260.0, 1.0));
    let drag = rig.state.wrist.scroll_drag.expect("drag started");
    assert_eq!(drag.hand, Hand::Right);

    // Left hand trigger held while right hand is dragging must not steal drag.
    rig.left.trigger_value = 1.0;
    rig.tick(rig.aim_px(180.0, 180.0, 1.0));
    let still = rig.state.wrist.scroll_drag.expect("right hand keeps drag");
    assert_eq!(still.hand, Hand::Right);
    assert_eq!(rig.state.wrist.toast_list.scroll_row(), 1);

    // Release right hand clears drag; held left hand must not hijack immediately.
    rig.tick(rig.aim_px(180.0, 180.0, 0.0));
    assert_eq!(rig.state.wrist.scroll_drag, None);

    // Simple press + release inside deadzone clears drag without scrolling.
    rig.left.trigger_value = 0.0;
    rig.tick(rig.aim_px(180.0, 260.0, 1.0));
    rig.tick(rig.aim_px(180.0, 260.0, 0.0));
    assert_eq!(rig.state.wrist.scroll_drag, None);
    assert_eq!(rig.state.wrist.toast_list.scroll_row(), 1);
    rig.tick(ray_missing_all());
}
