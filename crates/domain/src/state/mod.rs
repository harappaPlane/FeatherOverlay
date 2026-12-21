pub mod bar_step;
mod click;
pub mod grab;
mod helpers;
mod interaction;
mod interaction_choice;
pub mod keyboard;
mod keyboard_mods;
mod lifecycle;
pub mod pointer;
mod pointer_scroll;
mod sync;
mod tick;
mod visibility;
mod wrist_actions;
mod wrist_grab;
mod wrist_interact;
mod wrist_step;

use glam::{Affine3A, Vec2, Vec3};

use crate::config::AppConfig;
use crate::desktop_bar::{DesktopBarState, desktop_bar_relative_pose};
use crate::monitor::MonitorLayout;
use crate::pointer_filter::PointerFilter;
use crate::types::{
    DesktopBarAction, FrameInput, Hand, MouseBtn, OverlayId, WallClockKey, WristButtonAction,
    WristToast,
};
use crate::wrist::WristState;

use self::keyboard::KeyboardState;
use self::pointer::PointerState;

/// Minimum time without an active-hand hit before the cursor may switch hands.
pub const HAND_SWITCH_GRACE_MS: u64 = 300;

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
        smoothed_pose: Affine3A,
    },
    WristInteracting {
        hand: Hand,
        hovered_btn: Option<WristButtonAction>,
        pressed_btn: Option<WristButtonAction>,
    },
    BarInteracting {
        hand: Hand,
        hovered: Option<DesktopBarAction>,
        pressed: Option<DesktopBarAction>,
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
    pub desktop_bar_pose: Affine3A,
    pub keyboard_pose: Affine3A,
    pub desktop_bar: DesktopBarState,
    has_placed_desktop: bool,
    desktop_width_dirty: bool,
    desktop_size: (f32, f32),
    pub active_hand: Hand,
    prev_left: [bool; 5],
    prev_right: [bool; 5],
    prev_trigger_down: [bool; 2],
    last_active_hit_ms: Option<u64>,
    pub pointer: PointerState,
    pub keyboard: KeyboardState,
    pub wrist: WristState,
    pub pointer_filters: [PointerFilter; 2],
    pub filtered_rays: [Option<(Vec3, Vec3)>; 2],
    last_high_priority: bool,
    last_laser_visible: bool,
}

impl AppState {
    /// Creates a new [`AppState`] with initial configuration and monitor layout.
    #[must_use]
    pub fn new(config: AppConfig, monitor_layout: MonitorLayout) -> Self {
        let initial_idx = if config.display.initial_monitor >= monitor_layout.monitors.len() {
            monitor_layout.primary_index()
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
            desktop_bar_pose: Affine3A::IDENTITY,
            keyboard_pose: Affine3A::IDENTITY,
            desktop_bar: DesktopBarState::default(),
            has_placed_desktop: false,
            desktop_width_dirty: false,
            desktop_size: (1.2, 0.675),
            active_hand: Hand::Right,
            prev_left: [false; 5],
            prev_right: [false; 5],
            prev_trigger_down: [false; 2],
            last_active_hit_ms: None,
            pointer: PointerState::default(),
            keyboard: KeyboardState::default(),
            wrist: WristState::default(),
            pointer_filters: [PointerFilter::default(); 2],
            filtered_rays: [None; 2],
            last_high_priority: false,
            last_laser_visible: false,
        };
        state.recompute_desktop_size();
        state.desktop_bar_pose =
            desktop_bar_relative_pose(state.desktop_pose, state.desktop_size.1);
        state
    }

    /// Returns the effective runtime configuration (including wrist quick-settings edits).
    #[must_use]
    pub const fn effective_config(&self) -> &AppConfig {
        &self.config
    }

    /// Returns `true` when the desktop control bar is locked.
    #[must_use]
    pub const fn is_interaction_locked(&self) -> bool {
        self.desktop_bar.locked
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

    /// Injects a wrist toast event at `now_ms` (0 allocations, `Copy` payload).
    pub fn push_toast(&mut self, toast: WristToast, now_ms: u64) {
        self.wrist.push_toast(toast, now_ms);
    }

    /// Advances the state machine by one frame with zero heap allocations.
    pub fn tick(
        &mut self,
        input: &FrameInput,
        cfg: &AppConfig,
        out: &mut crate::commands::CommandBuffer,
    ) {
        let mins = input.now_ms / 60_000;
        let clock = WallClockKey::new(1, 1, 0, ((mins / 60) % 24) as u8, (mins % 60) as u8);
        self.tick_with_clock(input, cfg, Some(clock), out);
    }
}
