pub mod battery;
pub mod context;
pub mod error;
pub mod input;
pub mod openvr_capi;
pub mod overlay;

pub use battery::{BatteryPoller, TrackedDeviceBattery, sanitize_battery_sample};
pub use context::{
    DEFAULT_RETRY_INTERVAL, VrContext, VrEventAction, dxgi_adapter_index_from_table,
    is_retryable_init_error, set_application_auto_launch_from_table,
};
pub use error::{VrError, VrResult};
pub use input::{
    ACT_HAPTIC, ACTION_SET_GLOBAL, ACTION_SET_OVERLAY_ACTIVE, ACTION_SET_OVERLAY_GRAB_DEPTH,
    ACTION_SET_OVERLAY_SCROLL, HandActionHandles, PRIORITY_GLOBAL, PRIORITY_OVERLAY_ACTIVE,
    PollInputScope, ScopedActionSetDevices, ScopedActionSetHandles, VrInputAdapter,
    build_active_action_sets, build_active_action_sets_scoped, read_analog, read_analog_state,
    read_digital, read_digital_state, read_pose, resolve_hmd_pose, sample_hand_from_table,
    trigger_haptic_from_table, validate_manifest_path,
};
pub use openvr_capi::VR_OVERLAY_APP_KEY;
pub use overlay::{
    CONTENT_OVERLAY_COUNT, LASER_DOT_SLOT_INDEX, LASER_LEFT_DOT_SLOT_INDEX, LASER_LEFT_SLOT_INDEX,
    LASER_RIGHT_DOT_SLOT_INDEX, LASER_RIGHT_SLOT_INDEX, LASER_SLOT_INDEX, OVERLAY_SLOT_COUNT,
    OverlayManager, content_overlay_ids, is_premultiplied_overlay, overlay_slot_index,
};
