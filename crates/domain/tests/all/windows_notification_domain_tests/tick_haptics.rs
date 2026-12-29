use crate::common::single_monitor;
use domain::{AppState, DeviceRole, Hand, ToastKind, WristToast, new_command_buffer};

use super::support::{has_notification_haptic, hidden_input, notification_cfg};

#[test]
fn enabled_windows_notification_pushes_timestamped_toast_and_haptics_even_hidden() {
    for hand in [Hand::Left, Hand::Right] {
        let mut cfg = notification_cfg(true, 0.40);
        cfg.wrist.hand = hand;
        let mut state = AppState::new(cfg, single_monitor());
        let mut cmds = new_command_buffer();
        let mut input = hidden_input(10_000, None);
        state.tick(&input, &cfg, &mut cmds);
        assert!(!state.wrist.visible);

        input.now_ms = 10_011;
        input.incoming_toast = Some(WristToast::windows(100));
        state.tick(&input, &cfg, &mut cmds);
        assert!(
            !state.wrist.visible,
            "toast haptic must not require visibility"
        );
        assert!(has_notification_haptic(&cmds, hand));
        let entry = state.wrist.toast_list.entry_at(0).expect("toast");
        assert_eq!(entry.toast.kind, ToastKind::Windows { os_id: 100 });
        assert_eq!(entry.received_at_ms, 10_011);

        input.now_ms = 10_022;
        input.incoming_toast = None;
        state.tick(&input, &cfg, &mut cmds);
        assert!(!has_notification_haptic(&cmds, hand));
        assert_eq!(state.wrist.toast_list.len(), 1);
    }
}

#[test]
fn disabled_notifications_ignore_windows_toast_and_emit_no_notification_haptic() {
    let cfg = notification_cfg(false, 0.40);
    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
    let mut input = hidden_input(20_000, Some(WristToast::windows(101)));
    state.tick(&input, &cfg, &mut cmds);
    assert!(state.wrist.toast_list.is_empty());
    assert!(!has_notification_haptic(&cmds, cfg.wrist.hand));

    for now in [20_011_u64, 20_022] {
        input.now_ms = now;
        input.incoming_toast = None;
        state.tick(&input, &cfg, &mut cmds);
        assert!(state.wrist.toast_list.is_empty());
        assert!(!has_notification_haptic(&cmds, cfg.wrist.hand));
    }
}

#[test]
fn zero_notification_intensity_or_disabled_input_haptics_push_without_haptic() {
    let zero_intensity = notification_cfg(true, 0.0);
    let mut input_haptics_off = notification_cfg(true, 0.40);
    input_haptics_off.input.haptics_enabled = false;
    for (cfg, os_id, now_ms) in [
        (zero_intensity, 102, 30_000_u64),
        (input_haptics_off, 103, 40_000_u64),
    ] {
        let mut state = AppState::new(cfg, single_monitor());
        let mut cmds = new_command_buffer();
        let input = hidden_input(now_ms, Some(WristToast::windows(os_id)));
        state.tick(&input, &cfg, &mut cmds);
        assert!(!has_notification_haptic(&cmds, cfg.wrist.hand));
        let entry = state.wrist.toast_list.entry_at(0).expect("toast pushed");
        assert_eq!(entry.toast.kind, ToastKind::Windows { os_id });
        assert_eq!(entry.received_at_ms, now_ms);
        assert_eq!(state.wrist.toast_list.len(), 1);
    }
}

#[test]
fn low_battery_toast_still_pushes_when_notifications_disabled_without_notification_haptic() {
    let cfg = notification_cfg(false, 0.40);
    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
    let toast = WristToast::low_battery(DeviceRole::Hmd, 15);
    let mut input = hidden_input(50_000, Some(toast));
    state.tick(&input, &cfg, &mut cmds);
    assert!(!has_notification_haptic(&cmds, cfg.wrist.hand));
    assert_eq!(state.wrist.toast_list.len(), 1);
    let entry = state
        .wrist
        .toast_list
        .entry_at(0)
        .expect("low battery toast");
    assert_eq!(
        entry.toast.kind,
        ToastKind::LowBattery {
            role: DeviceRole::Hmd,
            percent: 15
        }
    );

    for now in [50_011_u64, 50_022] {
        input.now_ms = now;
        input.incoming_toast = None;
        state.tick(&input, &cfg, &mut cmds);
        assert!(!has_notification_haptic(&cmds, cfg.wrist.hand));
        assert_eq!(state.wrist.toast_list.len(), 1);
    }
}
