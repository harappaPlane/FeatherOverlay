use domain::{MAX_WRIST_TOASTS, ToastKind, WristToast, WristToastList};

#[test]
fn windows_toast_push_at_records_kind_and_received_time() {
    let mut list = WristToastList::new();
    list.push_at(WristToast::windows(42), 1_000);
    assert_eq!(list.len(), 1);
    let entry = list.entry_at(0).expect("entry");
    assert_eq!(entry.toast.kind, ToastKind::Windows { os_id: 42 });
    assert_eq!(entry.received_at_ms, 1_000);
    assert_eq!(entry.toast, WristToast::windows(42));
}

#[test]
fn duplicate_windows_os_id_replaces_entry_and_resets_scroll_without_growing() {
    let mut list = WristToastList::new();
    list.push_at(WristToast::windows(42), 1_000);
    list.push_at(WristToast::windows(42), 5_000);
    assert_eq!(list.len(), 1);
    let entry = list.entry_at(0).expect("entry");
    assert_eq!(entry.toast.kind, ToastKind::Windows { os_id: 42 });
    assert_eq!(entry.received_at_ms, 5_000);
    assert_eq!(list.scroll_row(), 0);

    let mut scrolled = WristToastList::new();
    scrolled.push_at(WristToast::windows(42), 100);
    for os_id in [1, 2, 3, 4] {
        scrolled.push_at(WristToast::windows(os_id), 200);
    }
    assert_eq!(scrolled.len(), 5);
    assert!(scrolled.scroll_by(1));
    assert_eq!(scrolled.scroll_row(), 1);
    scrolled.push_at(WristToast::windows(42), 6_000);
    assert_eq!(scrolled.len(), 5);
    assert_eq!(scrolled.scroll_row(), 0);
    let matching: Vec<_> = (0..scrolled.len())
        .filter_map(|idx| scrolled.entry_at(idx))
        .filter(|entry| matches!(entry.toast.kind, ToastKind::Windows { os_id: 42 }))
        .collect();
    assert_eq!(matching.len(), 1);
    assert_eq!(matching[0].received_at_ms, 6_000);
}

#[test]
fn push_at_seventeen_distinct_windows_ids_evicts_oldest_fifo() {
    let mut list = WristToastList::new();
    for os_id in 1..=17 {
        list.push_at(WristToast::windows(os_id), os_id as u64 * 1_000);
        assert!(list.len() <= MAX_WRIST_TOASTS);
    }
    assert_eq!(list.len(), MAX_WRIST_TOASTS);
    let newest = list.entry_at(0).expect("newest");
    assert_eq!(newest.toast.kind, ToastKind::Windows { os_id: 17 });
    assert_eq!(newest.received_at_ms, 17_000);
    let oldest = list.entry_at(MAX_WRIST_TOASTS - 1).expect("oldest");
    assert_eq!(oldest.toast.kind, ToastKind::Windows { os_id: 2 });
    assert_eq!(oldest.received_at_ms, 2_000);
    let ids: Vec<_> = (0..list.len())
        .filter_map(|idx| list.entry_at(idx))
        .map(|entry| match entry.toast.kind {
            ToastKind::Windows { os_id } => os_id,
            other => panic!("unexpected toast kind: {other:?}"),
        })
        .collect();
    assert!(!ids.contains(&1), "oldest os_id must be evicted");
    assert_eq!(ids.len(), MAX_WRIST_TOASTS);
}
