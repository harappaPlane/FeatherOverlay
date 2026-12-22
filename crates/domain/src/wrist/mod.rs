mod hit_test;
mod math;
mod state;

pub use hit_test::{
    BATTERY_DETAIL_BACK_RECT, BATTERY_DETAIL_BUTTONS, BATTERY_DETAIL_ROW_HEIGHT,
    BATTERY_DETAIL_ROW_STRIDE, BATTERY_DETAIL_ROW_Y_START, DOCK_BUTTONS, HOME_BUTTONS,
    QUICK_SETTINGS_BUTTONS, QUICK_SETTINGS_ROW_COUNT, QUICK_SETTINGS_ROW_HEIGHT,
    QUICK_SETTINGS_ROW_STRIDE, QUICK_SETTINGS_ROW_Y_START, WRIST_ASPECT_RATIO,
    WRIST_CLOCK_DIRTY_RECT, WRIST_DOCK_PLATE_RECT, WRIST_EXPANDED_PLATE_RECT, WRIST_GAP_Y_RANGE,
    WRIST_HOME_BATTERY_DIRTY_RECT, WRIST_HOME_BATTERY_HIT_RECT, WRIST_TEX_HEIGHT, WRIST_TEX_WIDTH,
    WRIST_TOAST_RECT, WRIST_UPPER_PLATE_RECT, WristButtonDef, battery_detail_row_rect,
    button_px_rect, hit_test_wrist, is_wrist_opaque_uv, wrist_buttons_for_view,
};
pub use math::{
    apply_quick_setting, batteries_changed, normalize_battery, update_wrist_visibility,
    wrist_gaze_dot, wrist_relative_transform, wrist_world_transform,
};
pub use state::{BATTERY_DETAIL_AUTO_CLOSE_MS, WRIST_TOAST_DURATION_MS, WristState};
