use crate::common;

use common::satellite_support::{
    aim_at_overlay_uv, satellite_size_meters, settle_satellite, uv_px,
};
use common::{
    ray_missing_all, single_monitor, wrist_cfg_zero_offset, wrist_frame, wrist_left_facing_hmd,
};
use domain::wrist::{
    WRIST_DRAG_SCROLL_DEADZONE_PX as WRIST_MOD_DEADZONE_PX,
    WRIST_DRAG_SCROLL_STEP_PX as WRIST_MOD_STEP_PX, WristScrollDrag, WristState,
};
use domain::{
    AppCommand, AppConfig, AppState, CommandBuffer, ControllerSample, Hand, HapticKind, OverlayId,
    WRIST_DRAG_SCROLL_DEADZONE_PX, WRIST_DRAG_SCROLL_STEP_PX, WristToast, new_command_buffer,
};
use glam::{Affine3A, Vec2};

const TOAST_W: f32 = 424.0;
const TOAST_H: f32 = 468.0;

struct ToastRig {
    cfg: AppConfig,
    state: AppState,
    cmds: CommandBuffer,
    left: ControllerSample,
    world: Affine3A,
    now: u64,
}

impl ToastRig {
    fn new(toasts: usize) -> Self {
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
            now,
        }
    }

    fn aim_px(&self, x: f32, y: f32, trigger: f32) -> ControllerSample {
        let size = satellite_size_meters(OverlayId::WristToast, &self.cfg);
        let mut c = aim_at_overlay_uv(self.world, size, uv_px(x, y, TOAST_W, TOAST_H));
        c.trigger_value = trigger;
        c
    }

    fn tick(&mut self, right: ControllerSample) {
        self.tick_dt(right, 1.0 / 90.0);
    }

    fn tick_dt(&mut self, right: ControllerSample, dt: f32) {
        self.now += 11;
        let mut input = wrist_frame(self.now, self.left, right);
        input.dt_secs = dt;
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
fn public_contract_constants_struct_and_default_field() {
    assert_eq!(WRIST_DRAG_SCROLL_STEP_PX, 80.0);
    assert_eq!(WRIST_MOD_STEP_PX, 80.0);
    assert_eq!(WRIST_DRAG_SCROLL_DEADZONE_PX, 12.0);
    assert_eq!(WRIST_MOD_DEADZONE_PX, 12.0);

    let drag = WristScrollDrag {
        hand: Hand::Right,
        target: OverlayId::WristToast,
        anchor_px_y: 120.0,
        dragged: false,
    };
    let copied: WristScrollDrag = drag;
    assert_eq!(drag, copied);
    assert_eq!(copied.hand, Hand::Right);
    assert_eq!(copied.target, OverlayId::WristToast);
    assert_eq!(copied.anchor_px_y, 120.0);
    assert!(!copied.dragged);
    assert!(!format!("{drag:?}").is_empty());

    assert_eq!(WristState::default().scroll_drag, None);
}

#[test]
fn toast_drag_deadzone_direction_haptics_and_plane_continuity() {
    let mut rig = ToastRig::new(8);
    assert_eq!(rig.state.wrist.toast_list.max_scroll(), 5);

    rig.tick(rig.aim_px(180.0, 120.0, 0.0));
    rig.tick(rig.aim_px(180.0, 120.0, 1.0));
    let start = rig.state.wrist.scroll_drag.expect("drag started on card");
    assert_eq!(start.hand, Hand::Right);
    assert_eq!(start.target, OverlayId::WristToast);
    assert!(!start.dragged);
    assert!((start.anchor_px_y - 120.0).abs() < 2.0);

    // Within deadzone: no drag activation, no scroll.
    rig.tick(rig.aim_px(180.0, 120.0 - (WRIST_DRAG_SCROLL_DEADZONE_PX - 2.0), 1.0));
    assert!(!rig.state.wrist.scroll_drag.expect("still dragging").dragged);
    assert_eq!(rig.state.wrist.toast_list.scroll_row(), 0);

    // Drag UP (smaller y) across transparent gap (y=190) and past top edge (y<0).
    let mut prev_row = 0_usize;
    let mut hover_ticks = 0_usize;
    let mut redraws = 0_usize;
    for y in [40.0_f32, -40.0, -120.0] {
        rig.tick(rig.aim_px(180.0, y, 1.0));
        let drag = rig.state.wrist.scroll_drag.expect("continuous plane drag");
        assert!(drag.dragged);
        let row = rig.state.wrist.toast_list.scroll_row();
        assert!(
            row > prev_row,
            "expected row > {prev_row} at y={y}, got {row}"
        );
        if rig.has_hover_tick() {
            hover_ticks += 1;
        }
        if rig.cmds.contains(&AppCommand::RedrawWristToast) {
            redraws += 1;
        }
        prev_row = row;
    }
    assert!(
        hover_ticks >= 3,
        "expected hover tick per step, got {hover_ticks}"
    );
    assert!(redraws >= 3, "expected redraw per step, got {redraws}");

    // Drag DOWN (larger y) scrolls back toward row 0.
    rig.tick(rig.aim_px(180.0, -40.0, 1.0));
    let row_back = rig.state.wrist.toast_list.scroll_row();
    assert!(
        row_back < prev_row,
        "expected scroll back {prev_row}->{row_back}"
    );
    assert!(rig.has_hover_tick());

    // Release clears drag state.
    rig.tick(rig.aim_px(180.0, -40.0, 0.0));
    assert_eq!(rig.state.wrist.scroll_drag, None);
}

#[test]
fn toast_drag_clamp_leaves_no_overscroll_debt() {
    let mut rig = ToastRig::new(5);
    let max_row = rig.state.wrist.toast_list.max_scroll();
    assert_eq!(max_row, 2);

    rig.tick(rig.aim_px(180.0, 260.0, 1.0));
    // Drag far past the bottom end (smaller y).
    for y in [180.0_f32, 100.0, 20.0, -60.0, -220.0, -380.0] {
        rig.tick(rig.aim_px(180.0, y, 1.0));
    }
    assert_eq!(rig.state.wrist.toast_list.scroll_row(), max_row);
    // Clamped extra step must not fire HoverTick.
    assert!(!rig.has_hover_tick());

    // Reversing by one step must respond immediately with no debt.
    rig.tick(rig.aim_px(180.0, -300.0, 1.0));
    assert_eq!(rig.state.wrist.toast_list.scroll_row(), max_row - 1);
    assert!(rig.has_hover_tick());

    // Drag far past the top start (larger y).
    for y in [-220.0_f32, -140.0, 100.0, 420.0, 620.0] {
        rig.tick(rig.aim_px(180.0, y, 1.0));
    }
    assert_eq!(rig.state.wrist.toast_list.scroll_row(), 0);
    assert!(!rig.has_hover_tick());

    // Reversing by one step upward must respond immediately.
    rig.tick(rig.aim_px(180.0, 540.0, 1.0));
    assert_eq!(rig.state.wrist.toast_list.scroll_row(), 1);
    assert!(rig.has_hover_tick());
    rig.tick(rig.aim_px(180.0, 540.0, 0.0));

    // Single-tick jump > 16 steps (> 1280px) to bottom must also leave no debt.
    rig.tick(rig.aim_px(180.0, 260.0, 1.0));
    rig.tick(rig.aim_px(180.0, -1400.0, 1.0));
    assert_eq!(rig.state.wrist.toast_list.scroll_row(), max_row);
    rig.tick(rig.aim_px(180.0, -1320.0, 1.0));
    assert_eq!(rig.state.wrist.toast_list.scroll_row(), max_row - 1);
    assert!(rig.has_hover_tick());
}

#[test]
fn toast_buttons_keep_click_and_stick_scroll_coexists() {
    let mut rig = ToastRig::new(6);
    // Dismiss button click must not start scroll_drag.
    rig.tick(rig.aim_px(382.0, 78.0, 1.0));
    assert_eq!(rig.state.wrist.scroll_drag, None);
    rig.tick(rig.aim_px(382.0, 78.0, 0.0));
    assert_eq!(rig.state.wrist.toast_list.len(), 5);
    assert_eq!(rig.state.wrist.scroll_drag, None);

    // Drag down 1 step, then stick scroll further, then drag back.
    rig.tick(rig.aim_px(180.0, 260.0, 1.0));
    rig.tick(rig.aim_px(180.0, 180.0, 1.0));
    assert_eq!(rig.state.wrist.toast_list.scroll_row(), 1);
    rig.tick(rig.aim_px(180.0, 180.0, 0.0));

    let mut stick = rig.aim_px(180.0, 120.0, 0.0);
    stick.stick = Vec2::new(0.0, -1.0);
    rig.tick_dt(stick, 0.2);
    rig.tick_dt(stick, 0.2);
    assert_eq!(rig.state.wrist.toast_list.scroll_row(), 2);

    rig.tick(rig.aim_px(180.0, 120.0, 1.0));
    rig.tick(rig.aim_px(180.0, 200.0, 1.0));
    assert_eq!(rig.state.wrist.toast_list.scroll_row(), 1);
    rig.tick(rig.aim_px(180.0, 200.0, 0.0));

    // Clear all button must still clear all without starting drag.
    rig.tick(rig.aim_px(346.0, 22.0, 1.0));
    assert_eq!(rig.state.wrist.scroll_drag, None);
    rig.tick(rig.aim_px(346.0, 22.0, 0.0));
    assert_eq!(rig.state.wrist.toast_list.len(), 0);
    rig.tick(ray_missing_all());
}
