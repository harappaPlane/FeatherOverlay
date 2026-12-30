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

/// Pure OS-notification delta tracker separating seen ids (`known_ids`) from
/// notifications actually surfaced to the wrist UI (`surfaced_ids`).
#[derive(Debug, Default)]
pub struct NotificationTracker {
    known_ids: HashSet<u32>,
    surfaced_ids: HashSet<u32>,
}

impl NotificationTracker {
    /// Seeds pre-existing OS notification ids without marking them as surfaced.
    #[must_use]
    pub fn seeded_ids(existing_ids: impl IntoIterator<Item = u32>) -> Self {
        Self {
            known_ids: existing_ids.into_iter().collect(),
            surfaced_ids: HashSet::new(),
        }
    }

    /// Marks `os_id` as known and returns `true` only if it was not already tracked.
    pub fn should_process_added(&mut self, os_id: u32) -> bool {
        self.known_ids.insert(os_id)
    }

    /// Marks a notification as surfaced on the wrist UI so OS removal emits `Removed`.
    pub fn mark_surfaced(&mut self, os_id: u32) {
        self.surfaced_ids.insert(os_id);
    }

    /// Stops surfacing `os_id` after VR dismissal while retaining it in `known_ids`
    /// until the OS list drops it (prevents zombie re-addition and echo `Removed`).
    pub fn mark_dismissed(&mut self, os_id: u32) {
        self.surfaced_ids.remove(&os_id);
    }

    /// Drops ids absent from `present_ids`, returning `(removed_known, removed_surfaced)`.
    pub fn reconcile_removals(&mut self, present_ids: &HashSet<u32>) -> (Vec<u32>, Vec<u32>) {
        let removed_known: Vec<u32> = self
            .known_ids
            .iter()
            .copied()
            .filter(|id| !present_ids.contains(id))
            .collect();
        let mut removed_surfaced = Vec::new();
        for &os_id in &removed_known {
            self.known_ids.remove(&os_id);
            if self.surfaced_ids.remove(&os_id) {
                removed_surfaced.push(os_id);
            }
        }
        (removed_known, removed_surfaced)
    }

    /// Returns whether `os_id` is currently known to the tracker.
    #[must_use]
    pub fn is_known(&self, os_id: u32) -> bool {
        self.known_ids.contains(&os_id)
    }

    /// Returns whether `os_id` is currently surfaced to the wrist UI.
    #[must_use]
    pub fn is_surfaced(&self, os_id: u32) -> bool {
        self.surfaced_ids.contains(&os_id)
    }
}

/// Reconciliation state owned exclusively by the worker thread.
pub(crate) struct ReconcileState {
    tracker: NotificationTracker,
    icon_cache: HashMap<String, Option<Vec<u8>>>,
}

impl ReconcileState {
    pub(crate) fn seeded(existing: &[UserNotification]) -> Self {
        Self {
            tracker: NotificationTracker::seeded_ids(existing.iter().filter_map(|item| {
                item.Id()
                    .inspect_err(|err| log::debug!("[notify] notification Id() failed: {err}"))
                    .ok()
            })),
            icon_cache: HashMap::new(),
        }
    }
}

/// Fetches the current OS toast notification list.
pub(crate) fn fetch_list(
    listener: &UserNotificationListener,
) -> windows::core::Result<Vec<UserNotification>> {
    let list = listener
        .GetNotificationsAsync(NotificationKinds::Toast)?
        .get()?;
    let count = list.Size()?;
    let mut out = Vec::with_capacity(usize::try_from(count).unwrap_or(0).min(64));
    for index in 0..count {
        if let Ok(notification) = list.GetAt(index) {
            out.push(notification);
        }
    }
    Ok(out)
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
    let list = match fetch_list(listener) {
        Ok(list) => list,
        Err(err) => {
            log::debug!("[notify] GetNotificationsAsync failed during reconciliation: {err}");
            return;
        }
    };
    let current_filter = filter.load();
    let mut present_ids: HashSet<u32> = HashSet::with_capacity(list.len());
    for notification in &list {
        let Ok(os_id) = notification.Id() else {
            continue;
        };
        present_ids.insert(os_id);
        if !state.tracker.should_process_added(os_id) {
            continue;
        }
        if !current_filter.enabled {
            continue;
        }
        let (app_name, aumid, payload) = extract_payload(notification, &mut state.icon_cache);
        if is_app_blocked(&app_name, &aumid, &current_filter.blocked_apps) {
            continue;
        }
        state.tracker.mark_surfaced(os_id);
        update_payloads(payloads, |map| {
            map.insert(os_id, Arc::new(payload));
        });
        if events_tx.send(NotificationEvent::Added(os_id)).is_err() {
            stop.store(true, Ordering::Release);
            return;
        }
    }
    let (removed_known, removed_surfaced) = state.tracker.reconcile_removals(&present_ids);
    if !removed_known.is_empty() {
        update_payloads(payloads, |map| {
            for &os_id in &removed_known {
                map.remove(&os_id);
            }
        });
    }
    for os_id in removed_surfaced {
        if events_tx.send(NotificationEvent::Removed(os_id)).is_err() {
            stop.store(true, Ordering::Release);
            return;
        }
    }
}

/// Drops the cached payload locally and dismisses the notification in the OS.
/// `known_ids` is retained until `reconcile()` confirms the id vanished from the OS list,
/// while `surfaced_ids` is cleared so no echo `Removed` or zombie re-addition is emitted.
pub(crate) fn handle_dismiss(
    listener: &UserNotificationListener,
    state: &mut ReconcileState,
    payloads: &ArcSwap<NotificationPayloadMap>,
    os_id: u32,
) {
    state.tracker.mark_dismissed(os_id);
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
