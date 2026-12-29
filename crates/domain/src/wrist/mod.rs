mod hit_test;
mod math;
mod satellite_geometry;
mod satellite_hit;
mod satellites;
mod state;
mod toast_list;
mod toast_list_ops;

pub use hit_test::{
    DOCK_BUTTONS, HOME_BUTTONS, QUICK_SETTINGS_BUTTONS, QUICK_SETTINGS_ROW_COUNT,
    QUICK_SETTINGS_ROW_HEIGHT, QUICK_SETTINGS_ROW_STRIDE, QUICK_SETTINGS_ROW_Y_START,
    WRIST_ASPECT_RATIO, WRIST_CLOCK_DIRTY_RECT, WRIST_DOCK_PLATE_RECT, WRIST_EXPANDED_PLATE_RECT,
    WRIST_GAP_Y_RANGE, WRIST_HOME_BATTERY_DIRTY_RECT, WRIST_HOME_BATTERY_HIT_RECT,
    WRIST_TEX_HEIGHT, WRIST_TEX_WIDTH, WRIST_UPPER_PLATE_RECT, WristButtonDef, button_px_rect,
    hit_test_wrist, is_wrist_opaque_uv, wrist_buttons_for_view,
};
pub use math::{
    apply_quick_setting, batteries_changed, normalize_battery, update_wrist_visibility,
    wrist_gaze_dot, wrist_relative_transform, wrist_world_transform,
};
pub use satellite_geometry::{
    satellite_local_offset, satellite_relative_transform, satellite_width_meters,
    satellite_world_transform,
};
pub use satellite_hit::{hit_test_wrist_media, hit_test_wrist_toast, is_wrist_toast_opaque_uv};
pub use satellites::{
    BATTERY_SLIDE_X_M, MEDIA_SLIDE_Y_M, SATELLITE_ANIM_DURATION_SECS, SATELLITE_GAP_PX,
    SatelliteAnim, SatelliteAnimStep, TOAST_SLIDE_X_M, WRIST_BATTERY_TEX_HEIGHT,
    WRIST_BATTERY_TEX_WIDTH, WRIST_DRAG_SCROLL_DEADZONE_PX, WRIST_DRAG_SCROLL_STEP_PX,
    WRIST_MEDIA_SEEK_DIRTY_RECT, WRIST_MEDIA_TEX_HEIGHT, WRIST_MEDIA_TEX_WIDTH,
    WRIST_TOAST_TEX_HEIGHT, WRIST_TOAST_TEX_WIDTH, satellite_dimensions_px,
};
pub use state::{WristScrollDrag, WristState};
pub use toast_list::{WristToastEntry, WristToastList};
