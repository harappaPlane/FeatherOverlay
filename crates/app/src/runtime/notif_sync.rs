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

/// Drains notification lifecycle events into pending toast/removal queues
/// using a fixed stack buffer (zero heap allocations).
pub(super) fn drain_notification_events(
    service: &NotificationService,
    pending_toasts: &mut PendingToastQueue,
    pending_os_removals: &mut PendingOsRemovalQueue,
) {
    let mut buffer = [None; MAX_WRIST_TOASTS];
    loop {
        let count = service.drain_events(&mut buffer);
        for slot in &mut buffer[..count] {
            match slot.take() {
                Some(NotificationEvent::Added(os_id)) => {
                    pending_toasts.push(WristToast::windows(os_id));
                }
                Some(NotificationEvent::Removed(os_id)) => pending_os_removals.push(os_id),
                None => {}
            }
        }
        if count < MAX_WRIST_TOASTS {
            break;
        }
    }
}
