pub mod battery;
pub mod context;
pub mod error;
pub mod input;
pub mod keyboard_glyphs;
pub mod keyboard_renderer;
pub mod openvr_capi;
pub mod overlay;

pub use battery::{BatteryPoller, TrackedDeviceBattery, sanitize_battery_sample};
pub use context::{
    DEFAULT_RETRY_INTERVAL, VrContext, VrEventAction, dxgi_adapter_index_from_table,
    is_retryable_init_error, set_application_auto_launch_from_table,
};
pub use error::{VrError, VrResult};
pub use input::{
    ACT_HAPTIC, ACTION_SET_GLOBAL, ACTION_SET_OVERLAY_ACTIVE, ACTION_SET_OVERLAY_SCROLL,
    PRIORITY_GLOBAL, PRIORITY_OVERLAY_ACTIVE, VrInputAdapter, build_active_action_sets,
    build_active_action_sets_scoped, resolve_hmd_pose, trigger_haptic_from_table,
    validate_manifest_path,
};
pub use keyboard_renderer::{DirtyRect, KEYBOARD_TEX_HEIGHT, KEYBOARD_TEX_WIDTH, KeyboardRenderer};
pub use openvr_capi::VR_OVERLAY_APP_KEY;
pub use overlay::OverlayManager;
