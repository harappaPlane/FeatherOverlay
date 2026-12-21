use app::{PendingToastQueue, tick_with_polled_input};
use domain::{
    AppConfig, AppState, BatteryAlertTracker, CommandBuffer, ControllerSample, DeviceBattery,
    DeviceRole, FrameInput, MAX_TRACKED_DEVICES, MonitorLayout, MonitorRect, WallClockKey,
    WristToast, new_command_buffer,
};
use glam::{Affine3A, Vec3};

struct Harness {
    cfg: AppConfig,
    state: AppState,
    cmds: CommandBuffer,
    queue: PendingToastQueue,
    clock: WallClockKey,
}

impl Harness {
    fn new(clock: WallClockKey) -> Self {
        let layout = MonitorLayout::from_monitors(&[MonitorRect {
            left: 0,
            top: 0,
            width: 1920,
            height: 1080,
            is_primary: true,
        }]);
        let mut cfg = AppConfig::default();
        cfg.input.pointer_smoothing = 0.0;
        cfg.wrist.offset_x = 0.0;
        cfg.wrist.offset_y = 0.0;
        cfg.wrist.offset_z = 0.0;
        cfg.wrist.rotation_x_deg = 0.0;
        Self {
            state: AppState::new(cfg, layout),
            cfg,
            cmds: new_command_buffer(),
            queue: PendingToastQueue::new(),
            clock,
        }
    }

    fn tick(&mut self, frame: FrameInput) -> WallClockKey {
        let clock = self.clock;
        tick_with_polled_input(
            &mut self.state,
            &self.cfg,
            Ok::<_, &str>(frame),
            &mut self.queue,
            || clock,
            &mut self.cmds,
        )
        .expect("polled Ok frame must succeed")
    }
}

fn visible_frame(now_ms: u64) -> FrameInput {
    FrameInput {
        now_ms,
        dt_secs: 1.0 / 90.0,
        hmd_pose: Affine3A::IDENTITY,
        left: ControllerSample {
            valid: true,
            pose: Affine3A::from_translation(Vec3::new(0.0, 0.0, -0.4)),
            ..Default::default()
        },
        ..Default::default()
    }
}

fn hidden_frame(now_ms: u64) -> FrameInput {
    FrameInput {
        now_ms,
        ..Default::default()
    }
}

fn low_bat(level: f32) -> DeviceBattery {
    DeviceBattery {
        present: true,
        level,
        is_charging: false,
    }
}

#[test]
fn multi_device_low_battery_and_transient_input_error_deliver_all_toasts_in_fifo_order() {
    let clock = WallClockKey::new(12, 21, 1, 12, 0);
    let mut h = Harness::new(clock);
    let mut tracker = BatteryAlertTracker::new();

    let mut bats = [DeviceBattery::default(); MAX_TRACKED_DEVICES];
    bats[1] = low_bat(0.18);
    bats[2] = low_bat(0.17);
    bats[3] = low_bat(0.12);
    h.queue.extend(tracker.evaluate_all(&bats));
    assert_eq!(h.queue.len(), 3);

    // Transient poll_frame_input error must preserve every queued toast untouched.
    let err: Result<FrameInput, &'static str> = Err("transient vr input failure");
    assert!(
        tick_with_polled_input(
            &mut h.state,
            &h.cfg,
            err,
            &mut h.queue,
            || clock,
            &mut h.cmds
        )
        .is_err()
    );
    assert_eq!(h.queue.len(), 3);
    assert_eq!(h.state.wrist.pending_toast, None);

    // First successful tick pops LeftController 18% and shows it immediately on the visible wrist.
    assert_eq!(h.tick(visible_frame(1_000)), clock);
    assert_eq!(h.queue.len(), 2);
    assert_eq!(
        h.state.wrist.active_toast(),
        Some(WristToast::low_battery(DeviceRole::LeftController, 18))
    );

    // While first toast is active (< 6s), queue must not pop the second toast.
    h.tick(visible_frame(4_000));
    assert_eq!(h.queue.len(), 2);
    assert_eq!(
        h.state.wrist.active_toast(),
        Some(WristToast::low_battery(DeviceRole::LeftController, 18))
    );

    // At +6s the first toast expires; next tick pops RightController 17%.
    h.tick(visible_frame(7_000));
    assert_eq!(h.state.wrist.active_toast(), None);
    assert_eq!(h.queue.len(), 2);

    h.tick(visible_frame(7_011));
    assert_eq!(h.queue.len(), 1);
    assert_eq!(
        h.state.wrist.active_toast(),
        Some(WristToast::low_battery(DeviceRole::RightController, 17))
    );

    // At +6s the second toast expires; next tick pops Tracker(0) 12%.
    h.tick(visible_frame(13_011));
    assert_eq!(h.state.wrist.active_toast(), None);
    h.tick(visible_frame(13_022));
    assert!(h.queue.is_empty());
    assert_eq!(
        h.state.wrist.active_toast(),
        Some(WristToast::low_battery(DeviceRole::Tracker(0), 12))
    );
}

#[test]
fn queue_holds_second_toast_while_wrist_hidden_and_overwrites_oldest_on_overflow() {
    let clock = WallClockKey::new(12, 21, 1, 12, 30);
    let mut h = Harness::new(clock);
    let first = WristToast::low_battery(DeviceRole::Hmd, 15);
    let second = WristToast::low_battery(DeviceRole::LeftController, 14);
    h.queue.push(first);
    h.queue.push(second);

    // Hidden wrist pops only the first toast into pending_toast and keeps the second queued.
    h.tick(hidden_frame(500));
    assert_eq!(h.state.wrist.pending_toast, Some(first));
    assert_eq!(h.state.wrist.active_toast(), None);
    assert_eq!(h.queue.len(), 1);

    h.tick(hidden_frame(10_000));
    assert_eq!(h.state.wrist.pending_toast, Some(first));
    assert_eq!(h.queue.len(), 1);

    // Showing the wrist activates the pending first toast and records the wall clock.
    assert_eq!(h.tick(visible_frame(10_500)), clock);
    assert_eq!(h.state.wrist.active_toast(), Some(first));
    assert_eq!(h.state.wrist.last_clock_key, Some(clock));
    assert_eq!(h.queue.len(), 1);

    // Ring buffer overflow overwrites the oldest entry while keeping FIFO order for remaining items.
    let mut ring = PendingToastQueue::new();
    for pct in 0..(MAX_TRACKED_DEVICES as u8 + 2) {
        ring.push(WristToast::low_battery(DeviceRole::Hmd, pct));
    }
    assert_eq!(ring.len(), MAX_TRACKED_DEVICES);
    assert_eq!(
        ring.pop_front(),
        Some(WristToast::low_battery(DeviceRole::Hmd, 2))
    );
    assert_eq!(ring.len(), MAX_TRACKED_DEVICES - 1);
}
