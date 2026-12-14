use glam::Vec2;

use crate::commands::{AppCommand, CommandBuffer};
use crate::config::InputConfig;
use crate::monitor::MonitorLayout;
use crate::types::MouseBtn;

const DRAG_THRESHOLD_PX: f64 = 4.0;
const WHEEL_DELTA: i32 = 120;
const SCROLL_RATE_SCALE: f32 = 10.0;

/// Desktop mouse pointer, double-click snap, and scroll accumulator state.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct PointerState {
    pub last_sent_abs: Option<(i32, i32)>,
    pub last_left_click_ms: Option<u64>,
    pub last_left_click_px: Option<(i32, i32)>,
    pub scroll_accum: f32,
}

impl PointerState {
    /// Clears cached cursor position and scroll accumulator (e.g. on hide).
    pub fn reset_hover(&mut self) {
        self.last_sent_abs = None;
        self.scroll_accum = 0.0;
    }

    /// Emits a deduplicated `MoveMouseAbs` command for hover tracking.
    pub fn emit_hover_move(
        &mut self,
        layout: &MonitorLayout,
        monitor_idx: usize,
        uv: Vec2,
        out: &mut CommandBuffer,
    ) {
        if let Some(abs) = layout.uv_to_sendinput_abs(monitor_idx, uv)
            && self.last_sent_abs != Some(abs)
        {
            self.last_sent_abs = Some(abs);
            out.push(AppCommand::MoveMouseAbs { x: abs.0, y: abs.1 });
        }
    }

    /// Starts a mouse button press, applying double-click coordinate snap for left clicks.
    pub fn begin_click(
        &mut self,
        now_ms: u64,
        right_click_mod: bool,
        monitor: (&MonitorLayout, usize),
        uv: Vec2,
        cfg: &InputConfig,
        out: &mut CommandBuffer,
    ) -> (MouseBtn, (i32, i32)) {
        let (layout, monitor_idx) = monitor;
        let button = if right_click_mod {
            MouseBtn::Right
        } else {
            MouseBtn::Left
        };
        let raw_px = layout.uv_to_virtual_px(monitor_idx, uv).unwrap_or((0, 0));
        let mut target_px = raw_px;

        if button == MouseBtn::Left
            && let (Some(prev_ms), Some(prev_px)) =
                (self.last_left_click_ms, self.last_left_click_px)
            && now_ms.saturating_sub(prev_ms) <= cfg.double_click_window_ms
        {
            let dx = (raw_px.0 - prev_px.0) as f64;
            let dy = (raw_px.1 - prev_px.1) as f64;
            if (dx * dx + dy * dy).sqrt() <= cfg.double_click_snap_radius_px as f64 {
                target_px = prev_px;
            }
        }

        let target_abs = if target_px == raw_px {
            layout.uv_to_sendinput_abs(monitor_idx, uv)
        } else {
            layout.virtual_px_to_sendinput_abs(target_px.0, target_px.1)
        };
        if let Some(abs) = target_abs
            && self.last_sent_abs != Some(abs)
        {
            self.last_sent_abs = Some(abs);
            out.push(AppCommand::MoveMouseAbs { x: abs.0, y: abs.1 });
        }

        out.push(AppCommand::MouseButton {
            button,
            pressed: true,
        });
        (button, target_px)
    }

    /// Updates cursor position and drag threshold detection while a mouse button is held.
    pub fn step_drag(
        &mut self,
        press_px: (i32, i32),
        is_dragging: &mut bool,
        layout: &MonitorLayout,
        monitor_idx: usize,
        uv: Vec2,
        out: &mut CommandBuffer,
    ) {
        self.emit_hover_move(layout, monitor_idx, uv, out);
        if !*is_dragging && let Some(cur_px) = layout.uv_to_virtual_px(monitor_idx, uv) {
            let dx = (cur_px.0 - press_px.0) as f64;
            let dy = (cur_px.1 - press_px.1) as f64;
            if (dx * dx + dy * dy).sqrt() > DRAG_THRESHOLD_PX {
                *is_dragging = true;
            }
        }
    }

    /// Completes a mouse click/drag and updates double-click snap history.
    pub fn end_click(
        &mut self,
        now_ms: u64,
        button: MouseBtn,
        is_dragging: bool,
        press_px: (i32, i32),
        out: &mut CommandBuffer,
    ) {
        out.push(AppCommand::MouseButton {
            button,
            pressed: false,
        });
        if button == MouseBtn::Left {
            if is_dragging {
                self.last_left_click_ms = None;
                self.last_left_click_px = None;
            } else {
                self.last_left_click_ms = Some(now_ms);
                self.last_left_click_px = Some(press_px);
            }
        }
    }

    /// Accumulates vertical thumbstick input and emits `MouseWheel` in `WHEEL_DELTA` steps.
    pub fn step_scroll(
        &mut self,
        stick_y: f32,
        dt_secs: f32,
        cfg: &InputConfig,
        out: &mut CommandBuffer,
    ) {
        if !stick_y.is_finite() || !dt_secs.is_finite() || dt_secs <= 0.0 {
            return;
        }
        if stick_y.abs() <= cfg.stick_deadzone {
            self.scroll_accum = 0.0;
            return;
        }
        self.scroll_accum += stick_y * cfg.scroll_sensitivity * dt_secs * SCROLL_RATE_SCALE;
        let steps = self.scroll_accum.trunc() as i32;
        if steps != 0 {
            self.scroll_accum -= steps as f32;
            out.push(AppCommand::MouseWheel {
                delta: steps * WHEEL_DELTA,
            });
        }
    }
}
