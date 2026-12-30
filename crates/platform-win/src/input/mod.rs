mod async_queue;
pub mod async_sender;
pub mod builder;
pub mod emergency;
pub mod locks;
pub mod tracker;

use std::mem::size_of;

use domain::MouseBtn;
use windows::Win32::UI::Input::KeyboardAndMouse::{INPUT, SendInput};

use crate::error::{PlatformError, PlatformResult};

pub use async_sender::{ASYNC_INPUT_QUEUE_CAP, AsyncWinInputSender};
pub use builder::{
    InputBatch, InputTracker, MAX_INPUT_BATCH, MAX_TRACKED_KEYS, build_key_scancode_input,
    build_mouse_button_input, build_mouse_move_input, build_mouse_wheel_input,
};
pub use emergency::{
    EmergencyReleaseReport, emergency_release_all_inputs, emergency_release_all_inputs_checked,
    emergency_release_all_inputs_with,
};
pub use locks::poll_keyboard_lock_states;

/// Win32 `SendInput` dispatcher with atomic batching and stuck-input release on [`Drop`].
#[derive(Default)]
pub struct WinInputSender {
    tracker: InputTracker,
    batch: InputBatch,
    skip_drop_release: bool,
}

impl WinInputSender {
    /// Creates a new `WinInputSender` with an empty batch and tracker.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Controls whether [`Drop`] skips its OS stuck-input release fallback.
    pub(crate) fn set_skip_drop_release(&mut self, skip: bool) {
        self.skip_drop_release = skip;
    }

    /// Returns a read-only view of the active stuck-input tracker.
    #[must_use]
    pub fn tracker(&self) -> &InputTracker {
        &self.tracker
    }

    /// Returns a read-only view of the currently queued batch.
    #[must_use]
    pub fn pending_batch(&self) -> &InputBatch {
        &self.batch
    }

    fn ensure_capacity(&mut self) -> PlatformResult<()> {
        if self.batch.len() >= MAX_INPUT_BATCH {
            self.flush_batch()?;
        }
        Ok(())
    }

    /// Queues an absolute virtual-desktop mouse move into the current tick's batch.
    ///
    /// If the batch is already full, flushes the current batch first before queueing.
    pub fn queue_mouse_move(&mut self, abs_x: i32, abs_y: i32) -> PlatformResult<()> {
        self.ensure_capacity()?;
        if !self.batch.push_mouse_move(abs_x, abs_y) {
            log::warn!("[input] input batch full; dropped mouse move");
        }
        Ok(())
    }

    /// Queues a mouse button press/release into the current tick's batch.
    ///
    /// The stuck-input tracker is updated only once `SendInput` actually accepts
    /// the event during [`flush_batch`](Self::flush_batch).
    pub fn queue_mouse_button(&mut self, button: MouseBtn, pressed: bool) -> PlatformResult<()> {
        self.ensure_capacity()?;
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
        self.ensure_capacity()?;
        if !self.batch.push_mouse_wheel(delta) {
            log::warn!("[input] input batch full; dropped mouse wheel event");
        }
        Ok(())
    }

    /// Queues a hardware scancode key press/release into the current tick's batch.
    ///
    /// The stuck-input tracker is updated only once `SendInput` actually accepts
    /// the event during [`flush_batch`](Self::flush_batch).
    pub fn queue_key_scancode(
        &mut self,
        scancode: u16,
        extended: bool,
        pressed: bool,
    ) -> PlatformResult<()> {
        self.ensure_capacity()?;
        if !self.batch.push_key_scancode(scancode, extended, pressed) {
            log::warn!("[input] input batch full; dropped key scancode event");
        }
        Ok(())
    }

    /// Atomically dispatches all queued inputs in a single Win32 `SendInput` call
    /// and clears the batch. Returns the number of events inserted by Windows.
    pub fn flush_batch(&mut self) -> PlatformResult<u32> {
        self.flush_batch_with(send_input_slice)
    }

    /// Dispatches the queued batch through `dispatch`, reflects only the OS-accepted
    /// prefix `&inputs[..sent]` into the stuck-input tracker, and **unconditionally**
    /// clears the batch even if `dispatch` fails (e.g. UIPI-blocked `SendInput`).
    pub fn flush_batch_with<F>(&mut self, dispatch: F) -> PlatformResult<u32>
    where
        F: FnOnce(&[INPUT]) -> PlatformResult<u32>,
    {
        if self.batch.is_empty() {
            return Ok(0);
        }
        let result = dispatch_slice(&mut self.tracker, self.batch.as_slice(), dispatch);
        self.batch.clear();
        result
    }

    /// Dispatches an arbitrary batch slice through `dispatch` and records the OS-accepted
    /// prefix into the stuck-input tracker and emergency release state.
    pub(crate) fn dispatch_batch_with<F>(
        &mut self,
        inputs: &[INPUT],
        dispatch: F,
    ) -> PlatformResult<u32>
    where
        F: FnOnce(&[INPUT]) -> PlatformResult<u32>,
    {
        dispatch_slice(&mut self.tracker, inputs, dispatch)
    }

    /// Releases every currently pressed mouse button and scancode key in a single
    /// atomic `SendInput` call, discarding any pending unsent press events.
    pub fn release_all_stuck_inputs(&mut self) -> PlatformResult<u32> {
        self.release_all_stuck_inputs_with(send_input_slice)
    }

    /// Same as [`release_all_stuck_inputs`](Self::release_all_stuck_inputs) but
    /// dispatches the release events through `dispatch` (test hook). Only the
    /// OS-accepted prefix of release events updates the tracker; unaccepted
    /// inputs remain tracked so a later release can retry them.
    pub fn release_all_stuck_inputs_with<F>(&mut self, dispatch: F) -> PlatformResult<u32>
    where
        F: FnOnce(&[INPUT]) -> PlatformResult<u32>,
    {
        self.batch.clear();
        if !self.tracker.has_stuck_inputs() {
            emergency::sync_emergency_state(&self.tracker);
            return Ok(0);
        }
        self.tracker.collect_release_inputs(&mut self.batch);
        let result = dispatch_slice(&mut self.tracker, self.batch.as_slice(), dispatch);
        self.batch.clear();
        result
    }
}

fn dispatch_slice<F>(
    tracker: &mut InputTracker,
    inputs: &[INPUT],
    dispatch: F,
) -> PlatformResult<u32>
where
    F: FnOnce(&[INPUT]) -> PlatformResult<u32>,
{
    if inputs.is_empty() {
        return Ok(0);
    }
    let result = dispatch(inputs);
    if let Ok(sent) = result {
        let accepted = (sent as usize).min(inputs.len());
        for input in &inputs[..accepted] {
            tracker.apply_accepted_input(input);
        }
        emergency::sync_emergency_state(tracker);
    }
    result
}

impl Drop for WinInputSender {
    fn drop(&mut self) {
        if self.skip_drop_release {
            return;
        }
        if let Err(err) = self.release_all_stuck_inputs() {
            log::error!("[input] failed to release stuck inputs on drop: {err}");
        }
    }
}

/// Dispatches `inputs` via `SendInput` with zero logging (safe for panic hooks).
pub fn send_input_slice_raw(inputs: &[INPUT]) -> PlatformResult<u32> {
    if inputs.is_empty() {
        return Ok(0);
    }
    // SAFETY: contiguous `INPUT` slice; `cbsize` matches `size_of::<INPUT>()`.
    let sent = unsafe { SendInput(inputs, size_of::<INPUT>() as i32) };
    if sent == 0 {
        return Err(PlatformError::win32(
            "SendInput",
            windows::core::Error::from_win32(),
        ));
    }
    Ok(sent)
}

fn send_input_slice(inputs: &[INPUT]) -> PlatformResult<u32> {
    let result = send_input_slice_raw(inputs);
    if let Ok(sent) = result
        && (sent as usize) < inputs.len()
    {
        log::warn!("[input] SendInput partial accept: {sent}/{}", inputs.len());
    }
    result
}
