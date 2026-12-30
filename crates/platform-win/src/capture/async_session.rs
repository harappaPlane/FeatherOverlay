use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};

use crate::capture::hub_types::HubSession;
use crate::error::PlatformResult;

type StarterJob = Box<dyn FnOnce() + Send>;
struct QueuedJob {
    run: StarterJob,
    failed: Arc<AtomicBool>,
}

struct StarterState {
    queue: VecDeque<QueuedJob>,
    in_flight: bool,
    shutdown: bool,
}

fn lock_unpoisoned<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn wait_unpoisoned<'a, T>(cvar: &Condvar, guard: MutexGuard<'a, T>) -> MutexGuard<'a, T> {
    cvar.wait(guard).unwrap_or_else(PoisonError::into_inner)
}
type StarterShared = Arc<(Mutex<StarterState>, Condvar)>;

struct WorkerExitGuard<'a> {
    shared: &'a StarterShared,
    in_flight_failed: Option<Arc<AtomicBool>>,
}

impl Drop for WorkerExitGuard<'_> {
    fn drop(&mut self) {
        let (lock, cvar) = &**self.shared;
        let mut state = lock_unpoisoned(lock);
        if let Some(failed) = self.in_flight_failed.take() {
            failed.store(true, Ordering::Release);
        }
        state.in_flight = false;
        state.shutdown = true;
        for pending in state.queue.drain(..) {
            pending.failed.store(true, Ordering::Release);
        }
        cvar.notify_all();
    }
}

/// Handle to a capture session initialized asynchronously on [`SessionStarter`].
///
/// Dropping `AsyncSession` cancels startup immediately without blocking the main thread; if the
/// background builder finishes afterward it sees `cancelled == true` and drops the session.
pub struct AsyncSession<S: Send + 'static> {
    cancelled: Arc<AtomicBool>,
    failed: Arc<AtomicBool>,
    monitor_closed: Arc<AtomicBool>,
    active: Arc<Mutex<Option<S>>>,
}

impl<S: Send + 'static> AsyncSession<S> {
    /// Returns `true` once the background builder succeeded and stored the live session.
    #[must_use]
    pub fn is_ready(&self) -> bool {
        lock_unpoisoned(&self.active).is_some()
    }

    /// Returns `true` when the background builder returned an error while not cancelled.
    #[must_use]
    pub fn is_failed(&self) -> bool {
        self.failed.load(Ordering::Acquire)
    }

    /// Returns the lock-free monitor-closed flag shared with `GraphicsCaptureItem::Closed`.
    #[must_use]
    pub fn is_monitor_closed_flag(&self) -> bool {
        self.monitor_closed.load(Ordering::Acquire)
    }
}

impl<S: Send + 'static> Drop for AsyncSession<S> {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::Release);
        let old = lock_unpoisoned(&self.active).take();
        drop(old);
    }
}

impl<S: Send + 'static> HubSession for AsyncSession<S> {
    fn is_monitor_closed(&self) -> bool {
        self.monitor_closed.load(Ordering::Acquire)
    }

    fn is_start_failed(&self) -> bool {
        self.failed.load(Ordering::Acquire)
    }
}

/// Persistent single-thread COM MTA worker that initializes WGC sessions off the 90Hz main loop.
pub struct SessionStarter {
    shared: Arc<(Mutex<StarterState>, Condvar)>,
    worker: Option<JoinHandle<()>>,
}

impl Default for SessionStarter {
    fn default() -> Self {
        Self::new()
    }
}

impl SessionStarter {
    /// Spawns the `"wgc-session-starter"` worker thread with COM MTA initialized.
    #[must_use]
    pub fn new() -> Self {
        let shared = Arc::new((
            Mutex::new(StarterState {
                queue: VecDeque::new(),
                in_flight: false,
                shutdown: false,
            }),
            Condvar::new(),
        ));
        let worker_shared = Arc::clone(&shared);
        let handle = thread::Builder::new()
            .name("wgc-session-starter".to_owned())
            .spawn(move || {
                let mut exit_guard = WorkerExitGuard {
                    shared: &worker_shared,
                    in_flight_failed: None,
                };
                let _com = match crate::com::init_com_mta() {
                    Ok(guard) => guard,
                    Err(err) => {
                        log::error!("[wgc] wgc-session-starter COM init failed: {err}");
                        return;
                    }
                };
                let (lock, cvar) = &*worker_shared;
                loop {
                    let job = {
                        let mut state = lock_unpoisoned(lock);
                        while state.queue.is_empty() && !state.shutdown {
                            state = wait_unpoisoned(cvar, state);
                        }
                        if let Some(job) = state.queue.pop_front() {
                            state.in_flight = true;
                            job
                        } else {
                            break;
                        }
                    };
                    exit_guard.in_flight_failed = Some(Arc::clone(&job.failed));
                    (job.run)();
                    exit_guard.in_flight_failed = None;
                    let mut state = lock_unpoisoned(lock);
                    state.in_flight = false;
                    if state.queue.is_empty() {
                        cvar.notify_all();
                    }
                }
            })
            .expect("failed to spawn wgc-session-starter thread");
        Self {
            shared,
            worker: Some(handle),
        }
    }

    /// Enqueues `build` on the background worker and returns a non-blocking [`AsyncSession`].
    pub fn spawn_session<S, F>(&self, monitor_closed: Arc<AtomicBool>, build: F) -> AsyncSession<S>
    where
        S: Send + 'static,
        F: FnOnce(&AtomicBool) -> PlatformResult<S> + Send + 'static,
    {
        let cancelled = Arc::new(AtomicBool::new(false));
        let failed = Arc::new(AtomicBool::new(false));
        let active = Arc::new(Mutex::new(None));

        let cancelled_w = Arc::clone(&cancelled);
        let failed_w = Arc::clone(&failed);
        let active_w = Arc::clone(&active);
        let job: StarterJob = Box::new(move || {
            if cancelled_w.load(Ordering::Acquire) {
                return;
            }
            match build(&cancelled_w) {
                Ok(session) => {
                    let mut slot = lock_unpoisoned(&active_w);
                    if !cancelled_w.load(Ordering::Acquire) {
                        *slot = Some(session);
                    } else {
                        drop(slot);
                        drop(session);
                    }
                }
                Err(err) => {
                    if !cancelled_w.load(Ordering::Acquire) {
                        failed_w.store(true, Ordering::Release);
                        log::error!("[capture] async session start failed: {err}");
                    }
                }
            }
        });

        let failed_job = Arc::clone(&failed);
        let (lock, cvar) = &*self.shared;
        let mut state = lock_unpoisoned(lock);
        if !state.shutdown {
            state.queue.push_back(QueuedJob {
                run: job,
                failed: failed_job,
            });
            cvar.notify_one();
        } else {
            failed.store(true, Ordering::Release);
        }
        AsyncSession {
            cancelled,
            failed,
            monitor_closed,
            active,
        }
    }

    /// Blocks until every queued and in-flight startup job has finished and dropped its result.
    pub fn drain_pending(&self) {
        let (lock, cvar) = &*self.shared;
        let mut state = lock_unpoisoned(lock);
        while !state.queue.is_empty() || state.in_flight {
            state = wait_unpoisoned(cvar, state);
        }
    }
}

impl Drop for SessionStarter {
    fn drop(&mut self) {
        let (lock, cvar) = &*self.shared;
        {
            let mut state = lock_unpoisoned(lock);
            state.shutdown = true;
            cvar.notify_all();
        }
        if let Some(handle) = self.worker.take()
            && handle.join().is_err()
        {
            log::error!("[wgc] wgc-session-starter worker thread panicked");
        }
    }
}
