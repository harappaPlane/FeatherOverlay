use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;

use arc_swap::ArcSwap;
use windows::UI::Notifications::Management::UserNotificationListener;
use windows::UI::Notifications::{NotificationKinds, UserNotification};

use super::extract::extract_payload;
use super::filter::is_app_blocked;
use super::{FilterState, NotificationEvent, NotificationPayloadMap};

/// Reconciliation state owned exclusively by the worker thread.
pub(crate) struct ReconcileState {
    known_ids: HashSet<u32>,
    icon_cache: HashMap<String, Option<Vec<u8>>>,
}

impl ReconcileState {
    pub(crate) fn seeded(existing: &[UserNotification]) -> Self {
        Self {
            known_ids: existing.iter().filter_map(|item| item.Id().ok()).collect(),
            icon_cache: HashMap::new(),
        }
    }
}

/// Fetches the current OS toast notification list.
pub(crate) fn fetch_list(listener: &UserNotificationListener) -> Option<Vec<UserNotification>> {
    let list = listener
        .GetNotificationsAsync(NotificationKinds::Toast)
        .ok()?
        .get()
        .ok()?;
    let count = list.Size().ok()?;
    let mut out = Vec::with_capacity(usize::try_from(count).unwrap_or(0).min(64));
    for index in 0..count {
        if let Ok(notification) = list.GetAt(index) {
            out.push(notification);
        }
    }
    Some(out)
}

/// Reconciles current OS notifications against the seeded state and emits deltas.
pub(crate) fn reconcile(
    listener: &UserNotificationListener,
    state: &mut ReconcileState,
    payloads: &ArcSwap<NotificationPayloadMap>,
    filter: &ArcSwap<FilterState>,
    events_tx: &Sender<NotificationEvent>,
    stop: &AtomicBool,
) {
    let Some(list) = fetch_list(listener) else {
        log::debug!("[notify] GetNotificationsAsync failed during reconciliation");
        return;
    };
    let current_filter = filter.load();
    let mut present_ids: HashSet<u32> = HashSet::with_capacity(list.len());
    for notification in &list {
        let Ok(os_id) = notification.Id() else {
            continue;
        };
        present_ids.insert(os_id);
        if state.known_ids.contains(&os_id) {
            continue;
        }
        state.known_ids.insert(os_id);
        if !current_filter.enabled {
            continue;
        }
        let (app_name, aumid, payload) = extract_payload(notification, &mut state.icon_cache);
        if is_app_blocked(&app_name, &aumid, &current_filter.blocked_apps) {
            continue;
        }
        update_payloads(payloads, |map| {
            map.insert(os_id, Arc::new(payload));
        });
        if events_tx.send(NotificationEvent::Added(os_id)).is_err() {
            stop.store(true, Ordering::Release);
            return;
        }
    }
    let removed: Vec<u32> = state
        .known_ids
        .iter()
        .copied()
        .filter(|id| !present_ids.contains(id))
        .collect();
    for os_id in removed {
        state.known_ids.remove(&os_id);
        update_payloads(payloads, |map| {
            map.remove(&os_id);
        });
        if events_tx.send(NotificationEvent::Removed(os_id)).is_err() {
            stop.store(true, Ordering::Release);
            return;
        }
    }
}

/// Drops the cached payload locally and dismisses the notification in the OS.
/// `known_ids` is retained until `reconcile()` confirms the id vanished from the OS list,
/// preventing zombie re-addition and duplicate haptics on delayed or failed removals.
pub(crate) fn handle_dismiss(
    listener: &UserNotificationListener,
    _state: &mut ReconcileState,
    payloads: &ArcSwap<NotificationPayloadMap>,
    os_id: u32,
) {
    update_payloads(payloads, |map| {
        map.remove(&os_id);
    });
    if let Err(err) = listener.RemoveNotification(os_id) {
        log::debug!("[notify] RemoveNotification({os_id}) failed: {err}");
    }
}

fn update_payloads(
    payloads: &ArcSwap<NotificationPayloadMap>,
    update: impl FnOnce(&mut NotificationPayloadMap),
) {
    let current = payloads.load_full();
    let mut next = (*current).clone();
    update(&mut next);
    payloads.store(Arc::new(next));
}
