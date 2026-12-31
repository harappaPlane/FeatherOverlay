use crate::types::OverlayId;

use super::hit_test::{WRIST_TEX_HEIGHT, WRIST_TEX_WIDTH};

pub const WRIST_MEDIA_TEX_WIDTH: u32 = 512;
pub const WRIST_MEDIA_TEX_HEIGHT: u32 = 116;
pub const WRIST_BATTERY_TEX_WIDTH: u32 = 424;
pub const WRIST_BATTERY_TEX_HEIGHT: u32 = 424;
pub const WRIST_TOAST_TEX_WIDTH: u32 = 424;
pub const WRIST_TOAST_TEX_HEIGHT: u32 = 468;

pub const SATELLITE_GAP_PX: f32 = 20.0;
pub const SATELLITE_ANIM_DURATION_SECS: f32 = 0.15;
pub const MEDIA_SLIDE_Y_M: f32 = 0.010;
pub const BATTERY_SLIDE_X_M: f32 = 0.012;
pub const TOAST_SLIDE_X_M: f32 = 0.010;
pub const WRIST_MEDIA_SEEK_DIRTY_RECT: (u32, u32, u32, u32) = (16, 84, 480, 26);
pub const WRIST_DRAG_SCROLL_STEP_PX: f32 = 80.0;
pub const WRIST_DRAG_SCROLL_DEADZONE_PX: f32 = 12.0;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct SatelliteAnimStep {
    pub show_overlay: bool,
    pub hide_overlay: bool,
    pub emit_alpha: Option<f32>,
    pub transform_changed: bool,
}

impl Eq for SatelliteAnimStep {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SatelliteAnim {
    pub progress: f32,
    pub target_open: bool,
    pub overlay_visible: bool,
    pub last_alpha_sent: f32,
}

impl Default for SatelliteAnim {
    fn default() -> Self {
        Self {
            progress: 0.0,
            target_open: false,
            overlay_visible: false,
            last_alpha_sent: -1.0,
        }
    }
}

impl SatelliteAnim {
    #[must_use]
    pub fn eased(&self) -> f32 {
        let p = if self.progress.is_finite() {
            self.progress.clamp(0.0, 1.0)
        } else {
            0.0
        };
        1.0 - (1.0 - p).powi(3)
    }

    #[must_use]
    pub const fn is_interactive(&self) -> bool {
        self.target_open && self.overlay_visible
    }

    pub fn reset_hidden(&mut self) {
        self.progress = 0.0;
        self.overlay_visible = false;
        self.last_alpha_sent = -1.0;
    }

    pub fn step(&mut self, dt_secs: f32) -> SatelliteAnimStep {
        let dt = if dt_secs.is_finite() && dt_secs > 0.0 {
            dt_secs
        } else {
            0.0
        };
        let prev_eased = self.eased();
        let delta = dt / SATELLITE_ANIM_DURATION_SECS;
        if self.target_open {
            self.progress = (self.progress + delta).min(1.0);
        } else {
            self.progress = (self.progress - delta).max(0.0);
        }
        let mut show_overlay = false;
        let mut hide_overlay = false;
        let mut emit_alpha = None;
        if self.target_open && !self.overlay_visible {
            self.overlay_visible = true;
            show_overlay = true;
        }
        let alpha = self.eased();
        if self.overlay_visible
            && (show_overlay
                || (alpha - self.last_alpha_sent).abs() > 1e-3
                || ((alpha == 0.0 || alpha == 1.0) && self.last_alpha_sent != alpha))
        {
            self.last_alpha_sent = alpha;
            emit_alpha = Some(alpha);
        }
        if !self.target_open && self.overlay_visible && self.progress <= 0.0 {
            self.progress = 0.0;
            self.overlay_visible = false;
            hide_overlay = true;
            self.last_alpha_sent = 0.0;
        }
        let transform_changed = show_overlay || (self.overlay_visible && prev_eased != alpha);
        SatelliteAnimStep {
            show_overlay,
            hide_overlay,
            emit_alpha,
            transform_changed,
        }
    }
}

#[must_use]
pub const fn satellite_dimensions_px(target: OverlayId) -> (u32, u32) {
    match target {
        OverlayId::WristMedia => (WRIST_MEDIA_TEX_WIDTH, WRIST_MEDIA_TEX_HEIGHT),
        OverlayId::WristBattery => (WRIST_BATTERY_TEX_WIDTH, WRIST_BATTERY_TEX_HEIGHT),
        OverlayId::WristToast => (WRIST_TOAST_TEX_WIDTH, WRIST_TOAST_TEX_HEIGHT),
        _ => (WRIST_TEX_WIDTH, WRIST_TEX_HEIGHT),
    }
}
