use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use arc_swap::ArcSwap;
use windows::Foundation::{AsyncStatus, TypedEventHandler};
use windows::UI::Notifications::Management::{
    UserNotificationListener, UserNotificationListenerAccessStatus,
};
use windows::UI::Notifications::UserNotificationChangedEventArgs;
use windows::Win32::Foundation::{APPMODEL_ERROR_NO_PACKAGE, ERROR_INSUFFICIENT_BUFFER};
use windows::Win32::Storage::Packaging::Appx::GetCurrentPackageFullName;
use windows::core::PWSTR;

use super::reconcile;
use super::{FilterState, NotificationEvent, NotificationPayloadMap, WorkerCommand};

const POLL_INTERVAL: Duration = Duration::from_millis(100);
const RECONCILE_INTERVAL: Duration = Duration::from_secs(5);
const POLL_FALLBACK_INTERVAL: Duration = Duration::from_secs(2);

pub(crate) fn run_worker(
    payloads: Arc<ArcSwap<NotificationPayloadMap>>,
    filter: Arc<ArcSwap<FilterState>>,
    events_tx: Sender<NotificationEvent>,
    cmd_rx: Receiver<WorkerCommand>,
    stop: Arc<AtomicBool>,
) {
    let _com = match crate::com::init_com_mta() {
        Ok(guard) => guard,
        Err(err) => {
            log::error!("[notify] worker COM MTA initialization failed: {err}");
            return;
        }
    };
    if !check_package_identity() {
        return;
    }
    let listener = match UserNotificationListener::Current() {
        Ok(listener) => listener,
        Err(err) => {
            log::warn!("[notify] UserNotificationListener::Current failed: {err}");
            return;
        }
    };
    if !request_access(&listener, &stop, &cmd_rx) {
        return;
    }
    let Some(existing) = reconcile::fetch_list(&listener) else {
        log::warn!("[notify] failed to enumerate existing Windows notifications");
        return;
    };
    let mut state = reconcile::ReconcileState::seeded(&existing);

    let dirty = Arc::new(AtomicBool::new(false));
    let dirty_flag = Arc::clone(&dirty);
    let handler =
        TypedEventHandler::<UserNotificationListener, UserNotificationChangedEventArgs>::new(
            move |_, _| {
                dirty_flag.store(true, Ordering::Release);
                Ok(())
            },
        );
    let token = match listener.NotificationChanged(&handler) {
        Ok(token) => Some(token),
        Err(err) => {
            log::warn!(
                "[notify] NotificationChanged subscription failed ({err}); continuing with polling fallback"
            );
            None
        }
    };
    let reconcile_interval = if token.is_some() {
        RECONCILE_INTERVAL
    } else {
        POLL_FALLBACK_INTERVAL
    };

    let mut last_reconcile: Option<Instant> = Some(Instant::now());
    while !stop.load(Ordering::Acquire) {
        let dirty_due = dirty.swap(false, Ordering::AcqRel);
        let fallback_due = last_reconcile.is_none_or(|at| at.elapsed() >= reconcile_interval);
        if dirty_due || fallback_due {
            last_reconcile = Some(Instant::now());
            reconcile::reconcile(&listener, &mut state, &payloads, &filter, &events_tx, &stop);
            if stop.load(Ordering::Acquire) {
                break;
            }
        }
        match cmd_rx.recv_timeout(POLL_INTERVAL) {
            Ok(WorkerCommand::Dismiss(os_id)) => {
                reconcile::handle_dismiss(&listener, &mut state, &payloads, os_id);
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }

    if let Some(token) = token
        && let Err(err) = listener.RemoveNotificationChanged(token)
    {
        log::debug!("[notify] RemoveNotificationChanged failed during teardown: {err}");
    }
}

fn check_package_identity() -> bool {
    let mut length = 0u32;
    // SAFETY: `length` is a valid out-pointer and a null buffer is the documented
    // way to query the required package full name length.
    let result = unsafe { GetCurrentPackageFullName(&mut length, PWSTR::null()) };
    if result == ERROR_INSUFFICIENT_BUFFER {
        return true;
    }
    if result == APPMODEL_ERROR_NO_PACKAGE {
        log::warn!(
            "[notify] no package identity found; run setup.bat to register the sparse package"
        );
    } else {
        log::warn!(
            "[notify] GetCurrentPackageFullName failed (code {}); run setup.bat to register the sparse package",
            result.0
        );
    }
    false
}

fn request_access(
    listener: &UserNotificationListener,
    stop: &AtomicBool,
    cmd_rx: &Receiver<WorkerCommand>,
) -> bool {
    let op = match listener.RequestAccessAsync() {
        Ok(op) => op,
        Err(err) => {
            log::warn!("[notify] UserNotificationListener access request failed: {err}");
            return false;
        }
    };
    loop {
        if stop.load(Ordering::Acquire) {
            if let Err(err) = op.Cancel() {
                log::debug!("[notify] RequestAccessAsync cancel failed: {err}");
            }
            return false;
        }
        let status = match op.Status() {
            Ok(status) => status,
            Err(err) => {
                log::warn!("[notify] RequestAccessAsync status check failed: {err}");
                return false;
            }
        };
        match status {
            AsyncStatus::Started => match cmd_rx.recv_timeout(POLL_INTERVAL) {
                Err(RecvTimeoutError::Disconnected) => {
                    if let Err(err) = op.Cancel() {
                        log::debug!("[notify] RequestAccessAsync cancel failed: {err}");
                    }
                    return false;
                }
                Ok(_) | Err(RecvTimeoutError::Timeout) => {}
            },
            AsyncStatus::Completed => break,
            AsyncStatus::Canceled | AsyncStatus::Error => {
                log::warn!("[notify] RequestAccessAsync ended with status {status:?}");
                return false;
            }
            _ => return false,
        }
    }
    let access = match op.GetResults() {
        Ok(status) => status,
        Err(err) => {
            log::warn!("[notify] UserNotificationListener access results failed: {err}");
            return false;
        }
    };
    if access == UserNotificationListenerAccessStatus::Allowed {
        return true;
    }
    log::warn!(
        "[notify] Windows notification access not granted (status {access:?}); enable it in Windows Settings"
    );
    false
}
