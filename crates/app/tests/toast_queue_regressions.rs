use app::{PendingToastQueue, tick_with_polled_input};
use domain::{
    AppConfig, AppState, BatteryAlertTracker, CommandBuffer, DeviceBattery, DeviceRole, FrameInput,
    MAX_TRACKED_DEVICES, MAX_WRIST_TOASTS, MediaTickState, MonitorLayout, WallClockKey, WristToast,
    new_command_buffer,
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
        let mut cfg = AppConfig::default();
        cfg.input.pointer_smoothing = 0.0;
        cfg.wrist.offset_x = 0.0;
        cfg.wrist.offset_y = 0.0;
        cfg.wrist.offset_z = 0.0;
        cfg.wrist.rotation_x_deg = 0.0;
        Self {
            state: AppState::new(cfg, MonitorLayout::default()),
            cfg,
            cmds: new_command_buffer(),
            queue: PendingToastQueue::new(),
            clock,
        }
    }

    fn tick_with(
        &mut self,
        polled: Result<FrameInput, &'static str>,
    ) -> Result<WallClockKey, &'static str> {
        let clock = self.clock;
        tick_with_polled_input(
            &mut self.state,
            &self.cfg,
            polled,
            MediaTickState::default(),
            &mut self.queue,
            || clock,
            &mut self.cmds,
        )
    }

    fn tick(&mut self, frame: FrameInput) -> WallClockKey {
        self.tick_with(Ok(frame))
            .expect("polled Ok frame must succeed")
    }
}

fn visible_frame(now_ms: u64) -> FrameInput {
    let mut frame = FrameInput {
        now_ms,
        dt_secs: 1.0 / 90.0,
        hmd_pose: Affine3A::IDENTITY,
        ..Default::default()
    };
    frame.left.valid = true;
    frame.left.pose = Affine3A::from_translation(Vec3::new(0.0, 0.0, -0.4));
    frame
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
        ..Default::default()
    }
}

fn toast_at(state: &AppState, idx: usize) -> Option<WristToast> {
    let entry = state.wrist.toast_list.entry_at(idx);
    entry.map(|item| item.toast)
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
    assert!(h.tick_with(err).is_err());
    assert_eq!(h.queue.len(), 3);
    assert!(h.state.wrist.toast_list.is_empty());

    // Each successful tick pops exactly one toast into the newest-first toast list.
    let first = WristToast::low_battery(DeviceRole::LeftController, 18);
    let second = WristToast::low_battery(DeviceRole::RightController, 17);
    let third = WristToast::low_battery(DeviceRole::Tracker(0), 12);

    assert_eq!(h.tick(visible_frame(1_000)), clock);
    assert!(h.state.wrist.visible);
    assert_eq!(h.queue.len(), 2);
    assert_eq!(h.state.wrist.toast_list.len(), 1);
    assert_eq!(toast_at(&h.state, 0), Some(first));

    h.tick(visible_frame(1_011));
    assert_eq!(h.queue.len(), 1);
    assert_eq!(h.state.wrist.toast_list.len(), 2);
    assert_eq!(toast_at(&h.state, 0), Some(second));
    assert_eq!(toast_at(&h.state, 1), Some(first));

    h.tick(visible_frame(1_022));
    assert!(h.queue.is_empty());
    assert_eq!(h.state.wrist.toast_list.len(), 3);
    assert_eq!(toast_at(&h.state, 0), Some(third));
    assert_eq!(toast_at(&h.state, 1), Some(second));
    assert_eq!(toast_at(&h.state, 2), Some(first));

    // Empty queue ticks never duplicate toasts or alter the retained stack.
    h.tick(visible_frame(1_033));
    assert_eq!(h.state.wrist.toast_list.len(), 3);
    assert_eq!(toast_at(&h.state, 0), Some(third));
}

#[test]
fn queue_drains_hidden_wrist_ticks_and_overwrites_oldest_on_overflow() {
    let clock = WallClockKey::new(12, 21, 1, 12, 30);
    let mut h = Harness::new(clock);
    let first = WristToast::low_battery(DeviceRole::Hmd, 15);
    let second = WristToast::low_battery(DeviceRole::LeftController, 14);
    h.queue.push(first);
    h.queue.push(second);

    // Hidden wrist still pops one toast per successful tick into the retained toast list.
    h.tick(hidden_frame(500));
    assert_eq!(h.state.wrist.toast_list.len(), 1);
    assert_eq!(toast_at(&h.state, 0), Some(first));
    assert_eq!(h.queue.len(), 1);
    assert_eq!(h.state.wrist.last_clock_key, None);

    h.tick(hidden_frame(10_000));
    assert_eq!(h.state.wrist.toast_list.len(), 2);
    assert_eq!(toast_at(&h.state, 0), Some(second));
    assert_eq!(toast_at(&h.state, 1), Some(first));
    assert!(h.queue.is_empty());
    assert_eq!(h.state.wrist.last_clock_key, None);

    // Showing the wrist records the wall clock while retaining the toast list.
    assert_eq!(h.tick(visible_frame(10_500)), clock);
    assert_eq!(h.state.wrist.last_clock_key, Some(clock));
    assert_eq!(h.state.wrist.toast_list.len(), 2);
    assert!(h.queue.is_empty());

    // Ring buffer overflow overwrites the oldest entry while keeping FIFO order.
    assert_eq!(MAX_WRIST_TOASTS, 16);
    let mut ring = PendingToastQueue::new();
    for pct in 0..(MAX_WRIST_TOASTS as u8 + 2) {
        ring.push(WristToast::low_battery(DeviceRole::Hmd, pct));
    }
    assert_eq!(ring.len(), MAX_WRIST_TOASTS);
    assert_eq!(
        ring.pop_front(),
        Some(WristToast::low_battery(DeviceRole::Hmd, 2))
    );
    assert_eq!(ring.len(), MAX_WRIST_TOASTS - 1);
}
