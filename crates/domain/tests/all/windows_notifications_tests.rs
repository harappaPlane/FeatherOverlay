use domain::{
    AppConfig, DeviceRole, MAX_WRIST_TOASTS, NotificationConfig, ToastKind, WristToast,
    WristToastList,
};

#[test]
fn notification_config_defaults_and_validation_bounds() {
    let def = NotificationConfig::default();
    assert!(def.enabled);
    assert!((def.haptics_intensity - 0.40).abs() < 1e-6);

    let mut cfg = AppConfig::default();
    assert!(cfg.notifications.enabled);
    assert!((cfg.notifications.haptics_intensity - 0.40).abs() < 1e-6);
    assert!(cfg.validate().is_ok());

    for valid in [0.0_f32, 0.001, 0.40, 1.0] {
        cfg.notifications.haptics_intensity = valid;
        assert!(cfg.validate().is_ok(), "valid={valid}");
    }
    for invalid in [
        -0.001_f32,
        1.001,
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
    ] {
        cfg.notifications.haptics_intensity = invalid;
        assert!(cfg.validate().is_err(), "invalid={invalid}");
    }
}

#[test]
fn windows_toast_dedup_bumps_to_front_and_updates_timestamp() {
    let mut list = WristToastList::new();
    let t1 = WristToast::windows(10);
    let t2 = WristToast::windows(20);
    let bat = WristToast::low_battery(DeviceRole::Hmd, 15);
    assert_eq!(t1.kind, ToastKind::Windows { os_id: 10 });

    list.push_at(t1, 1_000);
    list.push_at(bat, 2_000);
    list.push_at(t2, 3_000);
    assert_eq!(list.len(), 3);
    assert_eq!(
        list.entry_at(0).map(|e| (e.toast, e.received_at_ms)),
        Some((t2, 3_000))
    );
    assert_eq!(
        list.entry_at(1).map(|e| (e.toast, e.received_at_ms)),
        Some((bat, 2_000))
    );
    assert_eq!(
        list.entry_at(2).map(|e| (e.toast, e.received_at_ms)),
        Some((t1, 1_000))
    );

    // Updating os_id=10 moves it to index 0 without creating a duplicate.
    list.push_at(t1, 9_500);
    assert_eq!(list.len(), 3);
    assert_eq!(
        list.entry_at(0).map(|e| (e.toast, e.received_at_ms)),
        Some((t1, 9_500))
    );
    assert_eq!(
        list.entry_at(1).map(|e| (e.toast, e.received_at_ms)),
        Some((t2, 3_000))
    );
    assert_eq!(
        list.entry_at(2).map(|e| (e.toast, e.received_at_ms)),
        Some((bat, 2_000))
    );
}

#[test]
fn dismiss_entry_clear_all_os_ids_and_remove_by_os_id() {
    let mut list = WristToastList::new();
    let bat = WristToast::low_battery(DeviceRole::LeftController, 18);
    let w1 = WristToast::windows(101);
    let w2 = WristToast::windows(202);
    let w3 = WristToast::windows(303);
    list.push_at(bat, 100);
    list.push_at(w1, 200);
    list.push_at(w2, 300);
    list.push_at(w3, 400);

    // Dismissing visible slot 0 returns the Windows entry.
    let removed = list.dismiss_visible_slot_entry(0).expect("slot 0 entry");
    assert_eq!(removed.toast, w3);
    assert_eq!(removed.received_at_ms, 400);
    assert_eq!(list.dismiss_visible_slot_entry(3), None);

    // remove_by_os_id removes matching Windows toast, leaves low-battery untouched.
    assert!(list.remove_by_os_id(101));
    assert!(!list.remove_by_os_id(101));
    assert!(!list.remove_by_os_id(999));
    assert_eq!(list.len(), 2);

    // clear_all_os_ids empties list and collects only Windows OS IDs.
    let mut os_ids = [0_u32; MAX_WRIST_TOASTS];
    let count = list.clear_all_os_ids(&mut os_ids);
    assert_eq!(count, 1);
    assert_eq!(os_ids[0], 202);
    assert!(list.is_empty());
    assert_eq!(list.clear_all_os_ids(&mut os_ids), 0);
}
