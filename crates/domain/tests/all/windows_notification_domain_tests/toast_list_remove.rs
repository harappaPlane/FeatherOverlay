use domain::{DeviceRole, ToastKind, WristToast, WristToastList};

#[test]
fn dismiss_visible_slot_entry_returns_exact_entry_and_clamps_scroll() {
    let mut list = WristToastList::new();
    for os_id in 10..=15 {
        list.push_at(WristToast::windows(os_id), 1_000 + os_id as u64);
    }
    assert_eq!(list.len(), 6);
    assert!(list.scroll_by(2));
    assert_eq!(list.scroll_row(), 2);

    let removed = list
        .dismiss_visible_slot_entry(1)
        .expect("slot 1 must dismiss");
    assert_eq!(removed.toast.kind, ToastKind::Windows { os_id: 12 });
    assert_eq!(removed.received_at_ms, 1_012);
    assert_eq!(list.len(), 5);
    assert_eq!(list.scroll_row(), 2);

    let removed = list
        .dismiss_visible_slot_entry(2)
        .expect("slot 2 must dismiss");
    assert_eq!(removed.toast.kind, ToastKind::Windows { os_id: 10 });
    assert_eq!(removed.received_at_ms, 1_010);
    assert_eq!(list.len(), 4);
    assert_eq!(
        list.scroll_row(),
        1,
        "scroll_row clamps to max_scroll after dismissal"
    );
    for slot in [3usize, 4, 99] {
        assert_eq!(list.dismiss_visible_slot_entry(slot), None);
    }

    let mut empty = WristToastList::new();
    assert_eq!(empty.dismiss_visible_slot_entry(0), None);
    let mut two = WristToastList::new();
    two.push_at(WristToast::windows(1), 10);
    two.push_at(WristToast::windows(2), 20);
    assert_eq!(two.dismiss_visible_slot_entry(2), None);
    assert_eq!(two.dismiss_visible_slot_entry(3), None);
    assert_eq!(two.len(), 2);
}

#[test]
fn remove_by_os_id_removes_matching_windows_toast_and_clamps_scroll() {
    let mut list = WristToastList::new();
    list.push_at(WristToast::windows(1), 100);
    list.push_at(WristToast::low_battery(DeviceRole::Hmd, 15), 200);
    list.push_at(WristToast::windows(2), 300);
    list.push_at(WristToast::windows(3), 400);
    list.push_at(WristToast::windows(4), 500);
    assert_eq!(list.len(), 5);
    assert!(list.scroll_by(2));
    assert_eq!(list.scroll_row(), 2);

    assert!(list.remove_by_os_id(4));
    assert_eq!(list.len(), 4);
    assert_eq!(list.scroll_row(), 1);
    assert!(!list.remove_by_os_id(4));
    assert!(list.entry_at(2).is_some_and(|entry| matches!(
        entry.toast.kind,
        ToastKind::LowBattery {
            role: DeviceRole::Hmd,
            percent: 15
        }
    )));
    let ids: Vec<_> = (0..list.len())
        .filter_map(|idx| list.entry_at(idx))
        .filter_map(|entry| match entry.toast.kind {
            ToastKind::Windows { os_id } => Some(os_id),
            _ => None,
        })
        .collect();
    assert_eq!(ids, [3, 2, 1]);
}

#[test]
fn clear_all_os_ids_collects_only_windows_and_resets_list_scroll() {
    let mut list = WristToastList::new();
    list.push_at(WristToast::windows(7), 100);
    list.push_at(WristToast::windows(9), 200);
    list.push_at(WristToast::low_battery(DeviceRole::Hmd, 15), 300);
    list.push_at(WristToast::notice("notice"), 400);
    list.push_at(WristToast::windows(11), 500);
    list.push_at(WristToast::notice("other"), 600);
    assert!(list.scroll_by(2));
    assert_eq!(list.len(), 6);

    let mut out = [0u32; domain::MAX_WRIST_TOASTS];
    let count = list.clear_all_os_ids(&mut out);
    assert_eq!(count, 3);
    let mut ids: Vec<_> = out[..count].to_vec();
    ids.sort_unstable();
    assert_eq!(ids, [7, 9, 11]);
    assert!(list.is_empty());
    assert_eq!(list.scroll_row(), 0);
    assert_eq!(list.entry_at(0), None);

    let mut empty_out = [0u32; domain::MAX_WRIST_TOASTS];
    let empty_count = list.clear_all_os_ids(&mut empty_out);
    assert_eq!(empty_count, 0);
}
