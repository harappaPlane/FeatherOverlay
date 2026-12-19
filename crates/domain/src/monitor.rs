use arrayvec::ArrayVec;
use glam::Vec2;

use crate::types::MAX_MONITORS;

/// OS monitor rectangle in virtual desktop pixel coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MonitorRect {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
    pub is_primary: bool,
}

/// Virtual desktop bounding box and enumerated monitors.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MonitorLayout {
    pub virtual_x: i32,
    pub virtual_y: i32,
    pub virtual_width: i32,
    pub virtual_height: i32,
    pub monitors: ArrayVec<MonitorRect, MAX_MONITORS>,
}

impl MonitorLayout {
    /// Builds a [`MonitorLayout`] from a slice of monitors (up to `MAX_MONITORS`),
    /// computing the virtual desktop bounding box automatically.
    #[must_use]
    pub fn from_monitors(rects: &[MonitorRect]) -> Self {
        let mut monitors = ArrayVec::new();
        for rect in rects
            .iter()
            .filter(|r| r.width > 0 && r.height > 0)
            .take(MAX_MONITORS)
        {
            monitors.push(*rect);
        }
        if monitors.is_empty() {
            return Self::default();
        }
        let mut min_x = i32::MAX;
        let mut min_y = i32::MAX;
        let mut max_x = i32::MIN;
        let mut max_y = i32::MIN;
        for m in &monitors {
            min_x = min_x.min(m.left);
            min_y = min_y.min(m.top);
            max_x = max_x.max(m.left.saturating_add(m.width));
            max_y = max_y.max(m.top.saturating_add(m.height));
        }
        Self {
            virtual_x: min_x,
            virtual_y: min_y,
            virtual_width: max_x.saturating_sub(min_x),
            virtual_height: max_y.saturating_sub(min_y),
            monitors,
        }
    }

    /// Returns the index of the primary monitor, or `0` if none is marked primary.
    #[must_use]
    pub fn primary_index(&self) -> usize {
        self.monitors.iter().position(|m| m.is_primary).unwrap_or(0)
    }

    /// Maps normalized overlay UV `[0, 1]^2` on `monitor_idx` to virtual desktop pixel coordinates.
    #[must_use]
    pub fn uv_to_virtual_px(&self, monitor_idx: usize, uv: Vec2) -> Option<(i32, i32)> {
        if !uv.x.is_finite() || !uv.y.is_finite() {
            return None;
        }
        let mon = self.monitors.get(monitor_idx)?;
        if mon.width <= 0 || mon.height <= 0 || self.virtual_width <= 0 || self.virtual_height <= 0
        {
            return None;
        }
        let u = uv.x.clamp(0.0, 1.0) as f64;
        let v = uv.y.clamp(0.0, 1.0) as f64;
        let px_x = mon.left as f64 + u * (mon.width - 1) as f64;
        let px_y = mon.top as f64 + v * (mon.height - 1) as f64;
        Some((px_x.round() as i32, px_y.round() as i32))
    }

    /// Maps virtual desktop pixel coordinates to Win32 `SendInput` absolute coordinates `[0, 65535]`.
    #[must_use]
    pub fn virtual_px_to_sendinput_abs(&self, px_x: i32, px_y: i32) -> Option<(i32, i32)> {
        if self.virtual_width <= 0 || self.virtual_height <= 0 {
            return None;
        }
        let abs_x = scale_axis(px_x as f64, self.virtual_x, self.virtual_width);
        let abs_y = scale_axis(px_y as f64, self.virtual_y, self.virtual_height);
        Some((abs_x, abs_y))
    }

    /// Maps normalized overlay UV `[0, 1]^2` on `monitor_idx` to Win32 `SendInput`
    /// `MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK` coordinates `[0, 65535]`.
    #[must_use]
    pub fn uv_to_sendinput_abs(&self, monitor_idx: usize, uv: Vec2) -> Option<(i32, i32)> {
        if !uv.x.is_finite() || !uv.y.is_finite() {
            return None;
        }
        let mon = self.monitors.get(monitor_idx)?;
        if mon.width <= 0 || mon.height <= 0 || self.virtual_width <= 0 || self.virtual_height <= 0
        {
            return None;
        }
        let u = uv.x.clamp(0.0, 1.0) as f64;
        let v = uv.y.clamp(0.0, 1.0) as f64;
        let px_x = mon.left as f64 + u * (mon.width - 1) as f64;
        let px_y = mon.top as f64 + v * (mon.height - 1) as f64;
        let abs_x = scale_axis(px_x, self.virtual_x, self.virtual_width);
        let abs_y = scale_axis(px_y, self.virtual_y, self.virtual_height);
        Some((abs_x, abs_y))
    }
}

fn scale_axis(px: f64, virtual_origin: i32, virtual_span: i32) -> i32 {
    if virtual_span <= 1 {
        return 0;
    }
    let denom = (virtual_span - 1) as f64;
    let scaled = (((px - virtual_origin as f64) * 65535.0) / denom).round() as i32;
    scaled.clamp(0, 65535)
}
