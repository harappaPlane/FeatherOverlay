use crate::common;

use common::{
    ray_missing_all, single_monitor, wrist_cfg_zero_offset, wrist_frame, wrist_left_facing_hmd,
};
use domain::{
    AppCommand, AppState, BatteryAlertTracker, DeviceBattery, DeviceRole, FrameInput,
    MAX_TRACKED_DEVICES, OverlayId, ToastKind, WristToast, new_command_buffer,
};

fn battery(level: f32, is_charging: bool) -> DeviceBattery {
    DeviceBattery {
        present: true,
        level,
        is_charging,
    }
}

#[test]
fn evaluate_latches_only_returned_slot_and_still_clears_recovered_slots() {
    let mut tracker = BatteryAlertTracker::new();
    let mut bats = [DeviceBattery::default(); MAX_TRACKED_DEVICES];
    bats[1] = battery(0.18, false);
    bats[2] = battery(0.17, false);

    assert_eq!(
        tracker.evaluate(&bats),
        Some(WristToast::low_battery(DeviceRole::LeftController, 18))
    );
    assert_eq!(tracker.notified_mask(), 1_u16 << 1);
    assert!(tracker.is_notified(1) && !tracker.is_notified(2));

    // Slot 1 recovers while slot 2 is still unnotified: slot 1 clears and slot 2 fires.
    bats[1] = battery(0.30, false);
    assert_eq!(
        tracker.evaluate(&bats),
        Some(WristToast::low_battery(DeviceRole::RightController, 17))
    );
    assert_eq!(tracker.notified_mask(), 1_u16 << 2);
    assert!(!tracker.is_notified(1) && tracker.is_notified(2));

    // Subsequent call with no new low slots returns None without disturbing slot 2 latch.
    assert_eq!(tracker.evaluate(&bats), None);
    assert_eq!(tracker.notified_mask(), 1_u16 << 2);

    // Slot 1 dropping again fires because its latch was cleared on the previous evaluate.
    bats[1] = battery(0.15, false);
    assert_eq!(
        tracker.evaluate(&bats),
        Some(WristToast::low_battery(DeviceRole::LeftController, 15))
    );
    assert_eq!(tracker.notified_mask(), (1_u16 << 1) | (1_u16 << 2));
}

#[test]
fn toast_arriving_on_visible_to_hidden_transition_stays_queued_until_shown() {
    let cfg = wrist_cfg_zero_offset();
    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
    let left = wrist_left_facing_hmd();

    // Frame N-1: wrist is visible.
    state.tick(&wrist_frame(100, left, ray_missing_all()), &cfg, &mut cmds);
    assert!(state.wrist.visible);

    // Frame N: wrist transitions true -> false on the exact tick a toast arrives.
    let incoming = WristToast::low_battery(DeviceRole::RightController, 17);
    let mut hidden_frame = FrameInput {
        now_ms: 200,
        incoming_toast: Some(incoming),
        ..Default::default()
    };
    state.tick(&hidden_frame, &cfg, &mut cmds);
    assert!(!state.wrist.visible);
    assert!(cmds.contains(&AppCommand::SetOverlayVisible {
        target: OverlayId::Wrist,
        visible: false,
    }));
    assert_eq!(state.wrist.toast_list.len(), 1);
    assert_eq!(
        state.wrist.toast_list.entry_at(0).map(|e| e.toast),
        Some(incoming)
    );

    // Staying hidden for > 6 seconds must NOT expire the queued toast.
    hidden_frame.incoming_toast = None;
    for now in [1_000_u64, 6_500, 12_000] {
        hidden_frame.now_ms = now;
        state.tick(&hidden_frame, &cfg, &mut cmds);
        assert!(!state.wrist.visible);
        assert_eq!(state.wrist.toast_list.len(), 1);
        assert_eq!(
            state.wrist.toast_list.entry_at(0).map(|e| e.toast),
            Some(incoming)
        );
    }

    // Looking at the wrist again shows the queued toast and keeps it indefinitely.
    let mut redrew = false;
    let mut t = 15_000_u64;
    for _ in 0..20 {
        let shown_frame = wrist_frame(t, left, ray_missing_all());
        state.tick(&shown_frame, &cfg, &mut cmds);
        assert!(state.wrist.visible);
        redrew |= cmds.contains(&AppCommand::RedrawWristToast);
        t += 11;
    }
    assert!(
        redrew,
        "queued toast must trigger RedrawWristToast when shown"
    );
    assert_eq!(state.wrist.toast_list.len(), 1);
    assert_eq!(
        state.wrist.toast_list.entry_at(0).map(|e| e.toast),
        Some(incoming)
    );

    for _ in 0..5 {
        t += 10_000;
        let shown_frame = wrist_frame(t, left, ray_missing_all());
        state.tick(&shown_frame, &cfg, &mut cmds);
        assert_eq!(state.wrist.toast_list.len(), 1);
        assert_eq!(
            state.wrist.toast_list.entry_at(0).map(|e| e.toast),
            Some(incoming)
        );
    }
    assert!(state.wrist.toast_list.clear_all());
    assert!(state.wrist.toast_list.is_empty());
    assert!(!state.wrist.toast_list.clear_all());
}

#[test]
fn floor_percent_below_trigger_threshold_never_reports_twenty_percent() {
    for (level, expected) in [
        (0.1999_f32, 19_u8),
        (0.195, 19),
        (0.1901, 19),
        (0.009, 0),
        (0.0, 0),
    ] {
        let mut tracker = BatteryAlertTracker::new();
        let mut bats = [DeviceBattery::default(); MAX_TRACKED_DEVICES];
        bats[0] = battery(level, false);
        let toasts = tracker.evaluate_all(&bats);
        assert_eq!(toasts.len(), 1, "level={level}");
        assert_eq!(
            toasts[0].kind,
            ToastKind::LowBattery {
                role: DeviceRole::Hmd,
                percent: expected,
            },
            "level={level}"
        );
    }
}
