//! Shared geometry and behavior tokens for all overlay UI surfaces.

/// Corner radius of standard panels and popovers in pixels.
pub const PANEL_RADIUS_PX: f32 = 14.0;
/// Corner radius of the large wrist watch plate in pixels.
pub const WRIST_CARD_RADIUS_PX: f32 = 28.0;
/// Corner radius of virtual keyboard keys in pixels.
pub const KEY_RADIUS_PX: f32 = 6.0;
/// Corner radius of buttons in pixels.
pub const BUTTON_RADIUS_PX: f32 = 6.0;
/// Gap between adjacent keys in pixels.
pub const KEY_GAP_PX: f32 = 5.0;
/// Standard border stroke width in pixels.
pub const BORDER_WIDTH_PX: f32 = 1.0;
/// Inner top glass highlight thickness in pixels.
pub const GLASS_EDGE_TOP_PX: f32 = 1.5;
/// Inner bottom glass highlight thickness in pixels.
pub const GLASS_EDGE_BOTTOM_PX: f32 = 1.0;
/// Minimum interactive hit target size in points.
pub const MIN_HIT_TARGET_PT: f32 = 60.0;
/// Width of the wrist battery hit region in pixels.
pub const WRIST_BATTERY_HIT_WIDTH_PX: f32 = 88.0;
/// Height of the wrist battery hit region in pixels.
pub const WRIST_BATTERY_HIT_HEIGHT_PX: f32 = 60.0;
/// Margin added around dirty rectangles for partial texture uploads.
pub const DIRTY_RECT_MARGIN_PX: u32 = 2;
/// Minimum panel background alpha when transparency reduction is enabled.
pub const REDUCE_TRANSPARENCY_MIN_ALPHA: u8 = 224;
