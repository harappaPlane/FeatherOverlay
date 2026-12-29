pub mod capture;
pub mod com;
pub mod d3d;
pub mod dpi;
pub mod error;
pub mod input;
pub mod media;
pub mod monitor_enum;
pub mod notifications;
pub mod timer;
pub(crate) mod wic;

pub use capture::frame_handler::{
    is_frame_throttled, is_surface_compatible, needs_subresource_copy, should_skip_frame,
};
pub use capture::triple_buffer::{
    DEFAULT_DELAY_FRAMES, DelayedReleaseQueue, TripleBufferCore, capture_interval_ns,
};
pub use capture::triple_core::{
    DIRTY_BIT, IDX_MASK, TripleBufferConsumer, TripleBufferProducer, split_triple_buffer_core,
};
pub use capture::{
    AcquiredSlot, AsyncSession, CaptureHubCore, CapturedTexture, HubFrameUpdate, HubSession,
    HubSlot, MAX_HUB_WINDOWS, MonitorCaptureHub, SessionStarter, WgcCapturer,
};
pub use com::{ComMtaGuard, init_com_mta};
pub use d3d::D3dContext;
pub use dpi::{enable_per_monitor_dpi_awareness_v2, is_current_thread_pmv2};
pub use error::{PlatformError, PlatformResult};
pub use input::{
    ASYNC_INPUT_QUEUE_CAP, AsyncWinInputSender, EmergencyReleaseReport, InputBatch, InputTracker,
    MAX_INPUT_BATCH, MAX_TRACKED_KEYS, WinInputSender, build_key_scancode_input,
    build_mouse_button_input, build_mouse_move_input, build_mouse_wheel_input,
    emergency_release_all_inputs, emergency_release_all_inputs_checked,
    emergency_release_all_inputs_with, poll_keyboard_lock_states,
};
pub use media::{MEDIA_ARTWORK_SIZE, MediaDisplaySnapshot, MediaService};
pub use monitor_enum::{
    MonitorInfo, MonitorSnapshot, build_monitor_snapshot, compute_layout_hash, enumerate_monitors,
};
pub use notifications::{
    NOTIFICATION_ICON_SIZE, NotificationEvent, NotificationPayload, NotificationPayloadMap,
    NotificationService, NotificationTracker, is_app_blocked, split_toast_texts,
};
pub use timer::{HighResTimer, duration_to_due_time_100ns};
