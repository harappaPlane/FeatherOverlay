use domain::{DeviceBattery, MAX_TRACKED_DEVICES};

/// Per-frame polled inputs assembled by the runtime loop before the domain tick.
pub(super) struct FramePollInput {
    pub now_ms: u64,
    pub dt_secs: f32,
    pub batteries: [DeviceBattery; MAX_TRACKED_DEVICES],
}

impl FramePollInput {
    pub(super) const fn new(
        now_ms: u64,
        dt_secs: f32,
        batteries: [DeviceBattery; MAX_TRACKED_DEVICES],
    ) -> Self {
        Self {
            now_ms,
            dt_secs,
            batteries,
        }
    }
}
