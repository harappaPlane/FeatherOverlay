use std::sync::Arc;

use domain::{MAX_WRIST_TOASTS, WristToast};
use platform_win::{NotificationEvent, NotificationService};

use crate::config_watcher::RuntimeBundle;

use super::session::RuntimeResources;
use super::toast_queue::{PendingOsRemovalQueue, PendingToastQueue};

/// Pushes the latest notification filter into the background service whenever
/// the runtime bundle's notification generation advances.
pub(super) fn sync_notification_filter(
    res: &RuntimeResources,
    bundle: &RuntimeBundle,
    last_gen: &mut Option<u64>,
) {
    if *last_gen == Some(bundle.notifications_generation) {
        return;
    }
    res.notification_service.set_filter(
        bundle.config.notifications.enabled,
        Arc::clone(&bundle.blocked_apps),
    );
    *last_gen = Some(bundle.notifications_generation);
}

/// Drains notification events up to the minimum free capacity of both fixed queues,
/// leaving excess events buffered in the source channel for subsequent ticks (zero allocations).
pub fn drain_notification_events_with<F>(
    mut drain_fn: F,
    pending_toasts: &mut PendingToastQueue,
    pending_os_removals: &mut PendingOsRemovalQueue,
) -> usize
where
    F: FnMut(&mut [Option<NotificationEvent>]) -> usize,
{
    let budget = MAX_WRIST_TOASTS
        .saturating_sub(pending_toasts.len())
        .min(MAX_WRIST_TOASTS.saturating_sub(pending_os_removals.len()));
    if budget == 0 {
        return 0;
    }
    let mut buffer = [None; MAX_WRIST_TOASTS];
    let count = drain_fn(&mut buffer[..budget]).min(budget);
    for slot in &mut buffer[..count] {
        match slot.take() {
            Some(NotificationEvent::Added(os_id)) => {
                pending_toasts.push(WristToast::windows(os_id));
            }
            Some(NotificationEvent::Removed(os_id)) => pending_os_removals.push(os_id),
            None => {}
        }
    }
    count
}

/// Drains notification lifecycle events into pending toast/removal queues
/// without overflowing either fixed-capacity ring (zero heap allocations).
pub(super) fn drain_notification_events(
    service: &NotificationService,
    pending_toasts: &mut PendingToastQueue,
    pending_os_removals: &mut PendingOsRemovalQueue,
) {
    let _ = drain_notification_events_with(
        |buf| service.drain_events(buf),
        pending_toasts,
        pending_os_removals,
    );
}
