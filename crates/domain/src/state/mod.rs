pub mod grab;
mod helpers;
mod interaction;
pub mod keyboard;
mod lifecycle;
pub mod pointer;
mod wrist_actions;
mod wrist_step;

use glam::{Affine3A, Vec2, Vec3};

use crate::commands::CommandBuffer;
use crate::config::AppConfig;
use crate::monitor::MonitorLayout;
use crate::types::{FrameInput, Hand, LaserVisual, MouseBtn, OverlayId, WristButtonAction};
use crate::wrist::WristState;

use self::helpers::hand_idx;
use self::keyboard::KeyboardState;
use self::lifecycle::edges_of;
use self::pointer::PointerState;

/// Active interaction state of the overlay state machine.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum InteractionMode {
    Hidden,
    Idle,
    Hovering {
        hand: Hand,
        target: OverlayId,
        uv: Vec2,
    },
    ClickingOrDragging {
        hand: Hand,
        target: OverlayId,
        button: MouseBtn,
        press_screen_px: (i32, i32),
        raw_press_px: (i32, i32),
        press_abs: Option<(i32, i32)>,
        is_dragging: bool,
    },
    Grabbing {
        hand: Hand,
        target: OverlayId,
        local_dir: Vec3,
        local_rot: glam::Quat,
        current_dist: f32,
    },
    WristInteracting {
        hand: Hand,
        hovered_btn: Option<WristButtonAction>,
        pressed_btn: Option<WristButtonAction>,
    },
}

/// Pure deterministic core state updated once per frame via [`AppState::tick`].
#[derive(Debug, Clone, PartialEq)]
pub struct AppState {
    pub config: AppConfig,
    last_external_config: AppConfig,
    pub monitor_layout: MonitorLayout,
    pub current_monitor_idx: usize,
    pub mode: InteractionMode,
    pub desktop_visible: bool,
    pub keyboard_visible: bool,
    pub desktop_pose: Affine3A,
    pub keyboard_pose: Affine3A,
    has_placed_desktop: bool,
    desktop_width_dirty: bool,
    desktop_size: (f32, f32),
    pub active_hand: Hand,
    prev_left: [bool; 5],
    prev_right: [bool; 5],
    prev_trigger_down: [bool; 2],
    pub pointer: PointerState,
    pub keyboard: KeyboardState,
    pub wrist: WristState,
    last_high_priority: bool,
    last_laser_visible: bool,
}

impl AppState {
    /// Creates a new [`AppState`] with initial configuration and monitor layout.
    #[must_use]
    pub fn new(config: AppConfig, monitor_layout: MonitorLayout) -> Self {
        let initial_idx = if monitor_layout.monitors.is_empty()
            || config.display.initial_monitor >= monitor_layout.monitors.len()
        {
            0
        } else {
            config.display.initial_monitor
        };
        let mut state = Self {
            config,
            last_external_config: config,
            monitor_layout,
            current_monitor_idx: initial_idx,
            mode: InteractionMode::Idle,
            desktop_visible: true,
            keyboard_visible: false,
            desktop_pose: Affine3A::IDENTITY,
            keyboard_pose: Affine3A::IDENTITY,
            has_placed_desktop: false,
            desktop_width_dirty: false,
            desktop_size: (1.2, 0.675),
            active_hand: Hand::Right,
            prev_left: [false; 5],
            prev_right: [false; 5],
            prev_trigger_down: [false; 2],
            pointer: PointerState::default(),
            keyboard: KeyboardState::default(),
            wrist: WristState::default(),
            last_high_priority: false,
            last_laser_visible: false,
        };
        state.recompute_desktop_size();
        state
    }

    /// Returns the effective runtime configuration (including wrist quick-settings edits).
    #[must_use]
    pub const fn effective_config(&self) -> &AppConfig {
        &self.config
    }

    /// Returns `true` when the high-priority OpenVR action set should be active.
    #[must_use]
    pub const fn is_high_priority_active(&self) -> bool {
        matches!(
            self.mode,
            InteractionMode::Hovering { .. }
                | InteractionMode::ClickingOrDragging { .. }
                | InteractionMode::Grabbing { .. }
                | InteractionMode::WristInteracting { .. }
        )
    }

    /// Returns whether the desktop overlay is currently visible.
    #[must_use]
    pub const fn is_desktop_visible(&self) -> bool {
        self.desktop_visible
    }

    /// Returns the current desktop overlay physical dimensions `(width_m, height_m)`.
    #[must_use]
    pub const fn desktop_dimensions(&self) -> (f32, f32) {
        self.desktop_size
    }

    /// Advances the state machine by one frame with zero heap allocations.
    pub fn tick(&mut self, input: &FrameInput, cfg: &AppConfig, out: &mut CommandBuffer) {
        self.tick_with_clock(input, cfg, Some(input.now_ms / 1000), out);
    }

    /// Advances the state machine by one frame using an explicit wall-clock second
    /// for wrist watch clock redraws.
    pub fn tick_with_clock(
        &mut self,
        input: &FrameInput,
        cfg: &AppConfig,
        wall_clock_sec: Option<u64>,
        out: &mut CommandBuffer,
    ) {
        out.clear();
        self.sync_external_config(cfg, out);
        self.ensure_desktop_placed_and_sized(input, out);

        let (cur_trigger_down, trigger_rising) = self.compute_trigger_edges(input);

        self.handle_global_edges(input, out);
        let wrist_hit = wrist_step::update_wrist_and_raycast(self, input, wall_clock_sec, out);
        let mut laser = LaserVisual::default();
        let mut wrist_active = false;

        if matches!(self.mode, InteractionMode::Grabbing { .. }) {
            self.step_active_grab(input, out);
        } else if matches!(self.mode, InteractionMode::ClickingOrDragging { .. }) {
            laser = self.step_active_click(input, out);
        } else if let Some((opp_hand, hit)) = wrist_hit {
            wrist_active = true;
            laser = wrist_step::step_wrist_hit(
                self,
                opp_hand,
                hit,
                input,
                trigger_rising[hand_idx(opp_hand)],
                out,
            );
        } else if !self.desktop_visible {
            self.mode = InteractionMode::Hidden;
        } else {
            laser = self.step_idle_or_hover(input, trigger_rising, out);
        }

        if !wrist_active {
            wrist_step::clear_wrist_interaction(self);
        }
        wrist_step::flush_wrist_redraw(self, out);
        self.sync_high_priority_and_laser(laser, out);
        self.prev_left = edges_of(&input.left);
        self.prev_right = edges_of(&input.right);
        self.prev_trigger_down = cur_trigger_down;
    }
}
