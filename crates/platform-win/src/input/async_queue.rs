use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};

use crate::error::PlatformResult;
use crate::input::builder::InputBatch;

/// Bounded ring capacity of the asynchronous `SendInput` dispatch queue.
pub const ASYNC_INPUT_QUEUE_CAP: usize = 32;

pub(super) struct QueueOp {
    release_all: bool,
    batch: InputBatch,
}

impl QueueOp {
    const fn from_batch(batch: InputBatch) -> Self {
        Self {
            release_all: false,
            batch,
        }
    }

    fn release_all() -> Self {
        Self {
            release_all: true,
            batch: InputBatch::new(),
        }
    }

    pub(super) const fn is_release_all(&self) -> bool {
        self.release_all
    }

    pub(super) const fn batch(&self) -> &InputBatch {
        &self.batch
    }
}

pub(super) struct QueueState {
    queue: VecDeque<QueueOp>,
    shutdown: bool,
}

pub(super) type SharedQueue = (Mutex<QueueState>, Condvar);

fn lock_unpoisoned<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn wait_unpoisoned<'a, T>(cvar: &Condvar, guard: MutexGuard<'a, T>) -> MutexGuard<'a, T> {
    cvar.wait(guard).unwrap_or_else(PoisonError::into_inner)
}

pub(super) fn new_shared() -> Arc<SharedQueue> {
    Arc::new((
        Mutex::new(QueueState {
            queue: VecDeque::with_capacity(ASYNC_INPUT_QUEUE_CAP),
            shutdown: false,
        }),
        Condvar::new(),
    ))
}

pub(super) fn next_op(shared: &SharedQueue) -> Option<QueueOp> {
    let (lock, cvar) = shared;
    let mut state = lock_unpoisoned(lock);
    while state.queue.is_empty() && !state.shutdown {
        state = wait_unpoisoned(cvar, state);
    }
    if let Some(op) = state.queue.pop_front() {
        cvar.notify_all();
        Some(op)
    } else {
        None
    }
}

pub(super) fn enqueue_batch(shared: &SharedQueue, batch: InputBatch) -> PlatformResult<u32> {
    let count = batch.len() as u32;
    let move_only = batch.is_move_only();
    let (lock, cvar) = shared;
    let mut state = lock_unpoisoned(lock);
    if state.shutdown {
        return Ok(0);
    }
    if move_only
        && let Some(prev) = state.queue.back_mut()
        && !prev.release_all
        && prev.batch.is_move_only()
    {
        prev.batch = batch;
        cvar.notify_one();
        return Ok(count);
    }
    if state.queue.len() >= ASYNC_INPUT_QUEUE_CAP {
        if move_only {
            return Ok(0);
        }
        while state.queue.len() >= ASYNC_INPUT_QUEUE_CAP && !state.shutdown {
            state = wait_unpoisoned(cvar, state);
        }
        if state.shutdown {
            return Ok(0);
        }
    }
    state.queue.push_back(QueueOp::from_batch(batch));
    cvar.notify_one();
    Ok(count)
}

pub(super) fn enqueue_release_all(shared: &SharedQueue) -> PlatformResult<u32> {
    let (lock, cvar) = shared;
    let mut state = lock_unpoisoned(lock);
    while state.queue.len() >= ASYNC_INPUT_QUEUE_CAP && !state.shutdown {
        state = wait_unpoisoned(cvar, state);
    }
    if !state.shutdown {
        state.queue.push_back(QueueOp::release_all());
        cvar.notify_one();
    }
    Ok(0)
}

pub(super) fn request_shutdown(shared: &SharedQueue) {
    let (lock, cvar) = shared;
    let mut state = lock_unpoisoned(lock);
    state.shutdown = true;
    cvar.notify_all();
}
