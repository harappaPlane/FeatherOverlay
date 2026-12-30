use std::sync::Arc;

use domain::MAX_DESKTOP_WINDOWS;

use crate::capture::captured_texture::CapturedTexture;

/// Maximum number of desktop windows supported by [`crate::capture::hub::MonitorCaptureHub`].
///
/// Matches [`domain::MAX_DESKTOP_WINDOWS`] and fits in an 8-bit `window_mask`.
pub const MAX_HUB_WINDOWS: usize = MAX_DESKTOP_WINDOWS;

const _: () = assert!(MAX_HUB_WINDOWS <= 8);

/// Abstraction over a monitor capture session (WGC in production, fake in unit tests).
pub trait HubSession {
    /// Returns `true` if the underlying monitor capture item has closed (disconnected).
    fn is_monitor_closed(&self) -> bool;

    /// Returns `true` if an asynchronous session failed to start (triggers periodic retry
    /// via `has_active_session_for == false` without firing per-tick `has_closed_monitor` storms).
    fn is_start_failed(&self) -> bool {
        false
    }
}

/// Abstraction over a lock-free single-consumer triple-buffer slot store.
pub trait HubSlot {
    /// Consumer: acquires the latest published slot index (`0..3`), or `None` when
    /// no new frame has been published since the previous acquire.
    fn acquire_display(&self) -> Option<usize>;
}

/// Acquired triple-buffer generation and display texture index (`0..3`) returned
/// by [`crate::capture::hub_core::CaptureHubCore`].
#[derive(Debug, PartialEq, Eq)]
pub struct AcquiredSlot<T> {
    pub slot: Arc<T>,
    pub texture_index: usize,
}

impl<T> Clone for AcquiredSlot<T> {
    fn clone(&self) -> Self {
        Self {
            slot: Arc::clone(&self.slot),
            texture_index: self.texture_index,
        }
    }
}

/// Per-`HMONITOR` frame update emitted at most once per tick by the single consumer.
///
/// All windows whose bit is set in `window_mask` MUST receive this same texture
/// generation synchronously so no window retains a stale buffer across slot advances
/// or resizes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HubFrameUpdate<Tex = CapturedTexture> {
    /// Win32 `HMONITOR` handle whose triple buffer advanced.
    pub hmonitor: isize,
    /// Newly acquired display texture (shared zero-copy via `Arc` across windows).
    pub texture: Tex,
    /// Bitmask of attached window IDs (`bit i` set iff window `i` references `hmonitor`).
    pub window_mask: u8,
    /// `true` when the backing triple-buffer slot generation changed (`!Arc::ptr_eq`).
    pub resized: bool,
}

impl<Tex> HubFrameUpdate<Tex> {
    /// Returns `true` when `window_id` is included in this monitor's update mask.
    #[must_use]
    pub const fn includes_window(&self, window_id: u8) -> bool {
        (self.window_mask & window_bit(window_id)) != 0
    }

    /// Returns the number of windows targeted by this update.
    #[must_use]
    pub const fn window_count(&self) -> u32 {
        self.window_mask.count_ones()
    }
}

#[inline]
pub(crate) const fn window_bit(window_id: u8) -> u8 {
    if (window_id as usize) < MAX_HUB_WINDOWS {
        1u8 << window_id
    } else {
        0
    }
}
