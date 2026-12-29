use std::sync::mpsc;

use app::{
    PendingOsRemovalQueue, PendingToastQueue, drain_notification_events_with,
    tick_with_polled_input_and_removals,
};
use domain::{
    AppConfig, AppState, FrameInput, MAX_WRIST_TOASTS, MediaTickState, MonitorLayout, ToastKind,
    WallClockKey, WristToast, new_command_buffer,
};
use platform_win::NotificationEvent;

fn drain_from_rx(
    rx: &mpsc::Receiver<NotificationEvent>,
    out: &mut [Option<NotificationEvent>],
) -> usize {
    let mut count = 0;
    while count < out.len() {
        match rx.try_recv() {
            Ok(event) => {
                out[count] = Some(event);
                count += 1;
            }
            Err(_) => break,
        }
    }
    count
}

#[test]
fn burst_removed_events_never_overflow_or_leave_displayed_toasts_stuck() {
    let cfg = AppConfig::default();
    let mut state = AppState::new(cfg, MonitorLayout::default());
    let mut cmds = new_command_buffer();
    let mut pending_toasts = PendingToastQueue::new();
    let mut pending_removals = PendingOsRemovalQueue::new();
    let clock = WallClockKey::new(12, 29, 2, 18, 0);

    // Push 3 displayed Windows notifications into the wrist stack.
    for os_id in [101_u32, 102, 103] {
        state.wrist.push_toast(WristToast::windows(os_id), 1_000);
    }
    assert_eq!(state.wrist.toast_list.len(), 3);

    // Burst: the 3 displayed removals FIRST, followed by 20 unrelated removals (23 total).
    // Without bounded draining, the 16-slot ring overwrites 101, 102, 103 completely.
    let (tx, rx) = mpsc::channel();
    for os_id in [101_u32, 102, 103] {
        tx.send(NotificationEvent::Removed(os_id)).unwrap();
    }
    for extra in 200_u32..220 {
        tx.send(NotificationEvent::Removed(extra)).unwrap();
    }

    for tick in 0..40_u64 {
        drain_notification_events_with(
            |buf| drain_from_rx(&rx, buf),
            &mut pending_toasts,
            &mut pending_removals,
        );
        assert!(pending_toasts.len() <= MAX_WRIST_TOASTS);
        assert!(pending_removals.len() <= MAX_WRIST_TOASTS);

        let frame = FrameInput {
            now_ms: 2_000 + tick * 11,
            dt_secs: 1.0 / 90.0,
            ..Default::default()
        };
        tick_with_polled_input_and_removals(
            &mut state,
            &cfg,
            Ok::<_, &str>(frame),
            MediaTickState::default(),
            &mut pending_toasts,
            &mut pending_removals,
            || clock,
            &mut cmds,
        )
        .unwrap();
    }

    assert!(pending_removals.is_empty());
    assert!(
        rx.try_recv().is_err(),
        "all 23 events must be drained over time"
    );
    assert!(
        state.wrist.toast_list.is_empty(),
        "displayed Windows notifications must all be removed"
    );
}

#[test]
fn drain_budget_stops_when_either_pending_queue_is_full() {
    let mut pending_toasts = PendingToastQueue::new();
    let mut pending_removals = PendingOsRemovalQueue::new();
    for id in 0..(MAX_WRIST_TOASTS as u32) {
        pending_toasts.push(WristToast::windows(id));
    }

    let (tx, rx) = mpsc::channel();
    tx.send(NotificationEvent::Removed(999)).unwrap();
    tx.send(NotificationEvent::Added(1000)).unwrap();

    // When `pending_toasts` is full, zero events are drained so neither ring overwrites.
    let drained = drain_notification_events_with(
        |buf| drain_from_rx(&rx, buf),
        &mut pending_toasts,
        &mut pending_removals,
    );
    assert_eq!(drained, 0);
    assert_eq!(pending_toasts.len(), MAX_WRIST_TOASTS);
    assert!(pending_removals.is_empty());

    // Free one toast slot -> exactly one event is drained and preserved in order.
    let popped = pending_toasts.pop_front().expect("one toast");
    assert_eq!(popped.kind, ToastKind::Windows { os_id: 0 });
    let drained = drain_notification_events_with(
        |buf| drain_from_rx(&rx, buf),
        &mut pending_toasts,
        &mut pending_removals,
    );
    assert_eq!(drained, 1);
    assert_eq!(pending_removals.pop_front(), Some(999));
    assert_eq!(rx.try_recv().ok(), Some(NotificationEvent::Added(1000)));
}
