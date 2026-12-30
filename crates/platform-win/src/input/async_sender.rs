use std::sync::Arc;
use std::thread::{self, JoinHandle};

use domain::MouseBtn;
use windows::Win32::UI::Input::KeyboardAndMouse::INPUT;

use crate::error::PlatformResult;
pub use crate::input::async_queue::ASYNC_INPUT_QUEUE_CAP;
use crate::input::async_queue::{
    SharedQueue, enqueue_batch, enqueue_release_all, new_shared, next_op, request_shutdown,
};
use crate::input::builder::{InputBatch, MAX_INPUT_BATCH};
use crate::input::{WinInputSender, send_input_slice};

/// Non-blocking Win32 `SendInput` dispatcher executing atomic batches on a dedicated worker thread.
///
/// Pure mouse-move batches are coalesced against the tail of the queue when backed up so OS input
/// hook stalls never block the 90Hz main loop. Clicks, keys, wheel events, and `ReleaseAll` keep
/// strict FIFO ordering and are drained + released before [`Drop`] returns.
pub struct AsyncWinInputSender {
    batch: InputBatch,
    shared: Arc<SharedQueue>,
    worker: Option<JoinHandle<()>>,
}

impl Default for AsyncWinInputSender {
    fn default() -> Self {
        Self::new()
    }
}

struct ShutdownGuard<'a>(&'a Arc<SharedQueue>);

impl Drop for ShutdownGuard<'_> {
    fn drop(&mut self) {
        request_shutdown(self.0);
    }
}

impl AsyncWinInputSender {
    /// Spawns the dedicated `"win-input-dispatch"` thread backed by Win32 `SendInput`.
    #[must_use]
    pub fn new() -> Self {
        Self::with_dispatcher_inner(send_input_slice, true)
    }

    /// Spawns the worker thread using an injected batch dispatcher (useful for deterministic tests).
    pub fn with_dispatcher<F>(dispatch: F) -> Self
    where
        F: FnMut(&[INPUT]) -> PlatformResult<u32> + Send + 'static,
    {
        Self::with_dispatcher_inner(dispatch, false)
    }

    fn with_dispatcher_inner<F>(mut dispatch: F, allow_drop_fallback: bool) -> Self
    where
        F: FnMut(&[INPUT]) -> PlatformResult<u32> + Send + 'static,
    {
        let shared = new_shared();
        let worker_shared = Arc::clone(&shared);
        let handle = thread::Builder::new()
            .name("win-input-dispatch".to_owned())
            .spawn(move || {
                let _shutdown_guard = ShutdownGuard(&worker_shared);
                let mut local = WinInputSender::new();
                local.set_skip_drop_release(!allow_drop_fallback);
                loop {
                    match next_op(&worker_shared) {
                        Some(op) if op.is_release_all() => {
                            if let Err(err) = local.release_all_stuck_inputs_with(&mut dispatch) {
                                log::error!("[input] async release_all_stuck_inputs failed: {err}");
                            }
                        }
                        Some(op) => {
                            if let Err(err) =
                                local.dispatch_batch_with(op.batch().as_slice(), &mut dispatch)
                            {
                                log::error!("[input] async dispatch_batch failed: {err}");
                            }
                        }
                        None => {
                            if let Err(err) = local.release_all_stuck_inputs_with(&mut dispatch) {
                                log::error!(
                                    "[input] async shutdown release_all_stuck_inputs failed: {err}"
                                );
                            }
                            local.set_skip_drop_release(true);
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
        if !self.batch.push_mouse_move(abs_x, abs_y) {
            log::warn!("[input] input batch full; dropped mouse move");
        }
        Ok(())
    }

    /// Queues a mouse button press/release into the current tick's batch.
    pub fn queue_mouse_button(&mut self, button: MouseBtn, pressed: bool) -> PlatformResult<()> {
        if self.batch.len() >= MAX_INPUT_BATCH {
            self.flush_batch()?;
        }
        if !self.batch.push_mouse_button(button, pressed) {
            log::warn!("[input] input batch full; dropped mouse button event");
        }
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
        if !self.batch.push_mouse_wheel(delta) {
            log::warn!("[input] input batch full; dropped mouse wheel event");
        }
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
        if !self.batch.push_key_scancode(scancode, extended, pressed) {
            log::warn!("[input] input batch full; dropped key scancode event");
        }
        Ok(())
    }

    /// Enqueues the current staged batch for atomic execution on the worker thread.
    pub fn flush_batch(&mut self) -> PlatformResult<u32> {
        if self.batch.is_empty() {
            return Ok(0);
        }
        let batch = std::mem::take(&mut self.batch);
        enqueue_batch(&self.shared, batch)
    }

    /// Discards staged events and enqueues a full stuck-input release behind earlier queued ops.
    pub fn release_all_stuck_inputs(&mut self) -> PlatformResult<u32> {
        self.batch.clear();
        enqueue_release_all(&self.shared)
    }
}

impl Drop for AsyncWinInputSender {
    fn drop(&mut self) {
        self.batch.clear();
        request_shutdown(&self.shared);
        if let Some(handle) = self.worker.take()
            && handle.join().is_err()
        {
            log::error!("[input] win-input-dispatch worker thread panicked");
        }
    }
}
