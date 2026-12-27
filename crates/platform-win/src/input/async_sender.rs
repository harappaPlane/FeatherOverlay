use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};

use domain::MouseBtn;
use windows::Win32::UI::Input::KeyboardAndMouse::INPUT;

use crate::error::PlatformResult;
use crate::input::builder::{InputBatch, MAX_INPUT_BATCH};
use crate::input::{WinInputSender, send_input_slice};

/// Bounded ring capacity of the asynchronous `SendInput` dispatch queue.
pub const ASYNC_INPUT_QUEUE_CAP: usize = 32;

struct QueueOp {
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
}

struct QueueState {
    queue: VecDeque<QueueOp>,
    shutdown: bool,
}

/// Non-blocking Win32 `SendInput` dispatcher executing atomic batches on a dedicated worker thread.
///
/// Pure mouse-move batches are coalesced against the tail of the queue when backed up so OS input
/// hook stalls never block the 90Hz main loop. Clicks, keys, wheel events, and `ReleaseAll` keep
/// strict FIFO ordering and are drained + released before [`Drop`] returns.
pub struct AsyncWinInputSender {
    batch: InputBatch,
    shared: Arc<(Mutex<QueueState>, Condvar)>,
    worker: Option<JoinHandle<()>>,
}

impl Default for AsyncWinInputSender {
    fn default() -> Self {
        Self::new()
    }
}

impl AsyncWinInputSender {
    /// Spawns the dedicated `"win-input-dispatch"` thread backed by Win32 `SendInput`.
    #[must_use]
    pub fn new() -> Self {
        Self::with_dispatcher(send_input_slice)
    }

    /// Spawns the worker thread using an injected batch dispatcher (useful for deterministic tests).
    pub fn with_dispatcher<F>(mut dispatch: F) -> Self
    where
        F: FnMut(&[INPUT]) -> PlatformResult<u32> + Send + 'static,
    {
        let shared = Arc::new((
            Mutex::new(QueueState {
                queue: VecDeque::with_capacity(ASYNC_INPUT_QUEUE_CAP),
                shutdown: false,
            }),
            Condvar::new(),
        ));
        let worker_shared = Arc::clone(&shared);
        let handle = thread::Builder::new()
            .name("win-input-dispatch".to_owned())
            .spawn(move || {
                let mut local = WinInputSender::new();
                let (lock, cvar) = &*worker_shared;
                loop {
                    let op = {
                        let mut state = match lock.lock() {
                            Ok(guard) => guard,
                            Err(poisoned) => poisoned.into_inner(),
                        };
                        while state.queue.is_empty() && !state.shutdown {
                            state = match cvar.wait(state) {
                                Ok(guard) => guard,
                                Err(poisoned) => poisoned.into_inner(),
                            };
                        }
                        if let Some(op) = state.queue.pop_front() {
                            cvar.notify_all();
                            Some(op)
                        } else {
                            None
                        }
                    };
                    match op {
                        Some(op) if op.release_all => {
                            let _ = local.release_all_stuck_inputs_with(&mut dispatch);
                        }
                        Some(op) => {
                            let _ = local.dispatch_batch_with(op.batch.as_slice(), &mut dispatch);
                        }
                        None => {
                            let _ = local.release_all_stuck_inputs_with(&mut dispatch);
                            break;
                        }
                    }
                }
            })
            .expect("failed to spawn win-input-dispatch thread");
        Self {
            batch: InputBatch::new(),
            shared,
            worker: Some(handle),
        }
    }

    /// Queues an absolute virtual-desktop mouse move into the current tick's batch.
    pub fn queue_mouse_move(&mut self, abs_x: i32, abs_y: i32) -> PlatformResult<()> {
        if self.batch.len() >= MAX_INPUT_BATCH {
            self.flush_batch()?;
        }
        let _ = self.batch.push_mouse_move(abs_x, abs_y);
        Ok(())
    }

    /// Queues a mouse button press/release into the current tick's batch.
    pub fn queue_mouse_button(&mut self, button: MouseBtn, pressed: bool) -> PlatformResult<()> {
        if self.batch.len() >= MAX_INPUT_BATCH {
            self.flush_batch()?;
        }
        let _ = self.batch.push_mouse_button(button, pressed);
        Ok(())
    }

    /// Queues a vertical mouse wheel event into the current tick's batch.
    pub fn queue_mouse_wheel(&mut self, delta: i32) -> PlatformResult<()> {
        if delta == 0 {
            return Ok(());
        }
        if self.batch.len() >= MAX_INPUT_BATCH {
            self.flush_batch()?;
        }
        let _ = self.batch.push_mouse_wheel(delta);
        Ok(())
    }

    /// Queues a hardware scancode key press/release into the current tick's batch.
    pub fn queue_key_scancode(
        &mut self,
        scancode: u16,
        extended: bool,
        pressed: bool,
    ) -> PlatformResult<()> {
        if self.batch.len() >= MAX_INPUT_BATCH {
            self.flush_batch()?;
        }
        let _ = self.batch.push_key_scancode(scancode, extended, pressed);
        Ok(())
    }

    /// Enqueues the current staged batch for atomic execution on the worker thread.
    pub fn flush_batch(&mut self) -> PlatformResult<u32> {
        if self.batch.is_empty() {
            return Ok(0);
        }
        let batch = std::mem::take(&mut self.batch);
        let count = batch.len() as u32;
        let move_only = batch.is_move_only();
        let (lock, cvar) = &*self.shared;
        let mut state = match lock.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };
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
                state = match cvar.wait(state) {
                    Ok(guard) => guard,
                    Err(poisoned) => poisoned.into_inner(),
                };
            }
            if state.shutdown {
                return Ok(0);
            }
        }
        state.queue.push_back(QueueOp::from_batch(batch));
        cvar.notify_one();
        Ok(count)
    }

    /// Discards staged events and enqueues a full stuck-input release behind earlier queued ops.
    pub fn release_all_stuck_inputs(&mut self) -> PlatformResult<u32> {
        self.batch.clear();
        let (lock, cvar) = &*self.shared;
        let mut state = match lock.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };
        while state.queue.len() >= ASYNC_INPUT_QUEUE_CAP && !state.shutdown {
            state = match cvar.wait(state) {
                Ok(guard) => guard,
                Err(poisoned) => poisoned.into_inner(),
            };
        }
        if !state.shutdown {
            state.queue.push_back(QueueOp::release_all());
            cvar.notify_one();
        }
        Ok(0)
    }
}

impl Drop for AsyncWinInputSender {
    fn drop(&mut self) {
        self.batch.clear();
        let (lock, cvar) = &*self.shared;
        {
            let mut state = match lock.lock() {
                Ok(guard) => guard,
                Err(poisoned) => poisoned.into_inner(),
            };
            state.shutdown = true;
            cvar.notify_all();
        }
        if let Some(handle) = self.worker.take() {
            let _ = handle.join();
        }
    }
}
