pub mod capture;
pub mod d3d;
pub mod dpi;
pub mod error;
pub mod input;
pub mod monitor_enum;
pub mod timer;

pub use capture::triple_buffer::{
    DEFAULT_DELAY_FRAMES, DelayedReleaseQueue, TripleBufferSlot, TripleBufferState,
    capture_interval_ns, pick_write_index,
};
pub use capture::{CapturedTexture, WgcCapturer};
pub use d3d::D3dContext;
pub use dpi::enable_per_monitor_dpi_awareness_v2;
pub use error::{PlatformError, PlatformResult};
pub use input::{
    InputBatch, InputTracker, MAX_INPUT_BATCH, MAX_TRACKED_KEYS, WinInputSender,
    build_key_scancode_input, build_mouse_button_input, build_mouse_move_input,
    build_mouse_wheel_input,
};
pub use monitor_enum::{
    MonitorInfo, MonitorSnapshot, build_monitor_snapshot, compute_layout_hash, enumerate_monitors,
};
pub use timer::{HighResTimer, duration_to_due_time_100ns};
