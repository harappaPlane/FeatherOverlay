mod bar_drag;
mod bar_radial;
pub mod bar_step;
mod click;
mod gather;
pub mod grab;
mod grab_scale;
mod grab_scale_apply;
mod grab_step;
mod hand_switch;
mod helpers;
mod hit_classify;
mod interaction;
mod interaction_choice;
pub mod keyboard;
mod keyboard_locks;
mod keyboard_mods;
mod keyboard_release;
mod keyboard_repeat;
mod keyboard_step;
mod keyboard_types;
mod lifecycle;
mod mode;
pub mod pointer;
mod pointer_scroll;
mod priority;
mod radial_closed;
mod radial_geom;
mod radial_open;
mod raycast;
mod settings_actions;
mod settings_effects;
mod settings_interact;
mod settings_slider;
mod settings_step;
mod sync;
mod tick;
mod tick_modal;
mod visibility;
mod window_actions;
mod windows;
mod wrist_actions;
mod wrist_drag_scroll;
mod wrist_grab;
mod wrist_hit_step;
mod wrist_interact;
mod wrist_raycast;
mod wrist_satellite_emit;
mod wrist_satellite_interact;
mod wrist_satellites;
mod wrist_scroll;
mod wrist_step;
mod wrist_toast_interact;
use glam::{Affine3A, Vec3};

use crate::config::AppConfig;
use crate::monitor::MonitorLayout;
use crate::pointer_filter::PointerFilter;
use crate::settings::SettingsState;
use crate::types::{
    DesktopBarPopover, FrameInput, Hand, MAX_DESKTOP_WINDOWS, WallClockKey, WindowId, WristToast,
};
use crate::wrist::WristState;

pub use self::grab_scale::GrabScaleState;
pub use self::keyboard::KeyboardState;
pub use self::mode::{DesktopWindowState, InteractionMode};
pub use self::pointer::PointerState;
/// Pure deterministic core state updated once per frame via [`AppState::tick`].
#[derive(Debug, Clone, PartialEq)]
pub struct AppState {
    pub config: AppConfig,
    last_external_config: AppConfig,
    pub monitor_layout: MonitorLayout,
    pub windows: [Option<DesktopWindowState>; MAX_DESKTOP_WINDOWS],
    pub popover: DesktopBarPopover,
    pub gather_active: bool,
    pub focused_window: Option<WindowId>,
    pub mode: InteractionMode,
    pub desktop_visible: bool,
    pub keyboard_visible: bool,
    pub keyboard_pose: Affine3A,
    windows_layout_dirty: bool,
    pub active_hand: Hand,
    prev_left: [bool; 5],
    prev_right: [bool; 5],
    prev_trigger_down: [bool; 2],
    prev_actions_sampled: [bool; 2],
    trigger_rearm: [bool; 2],
    grab_rearm: [bool; 2],
    pub(super) grab_scale_rearm: bool,
    pub pointer: PointerState,
    pub keyboard: KeyboardState,
    pub wrist: WristState,
    pub settings: SettingsState,
    pub pointer_filters: [PointerFilter; 2],
    pub filtered_rays: [Option<(Vec3, Vec3)>; 2],
    last_high_priority: bool,
    high_priority_hands: [bool; 2],
    last_laser_visible: [bool; 2],
}

impl AppState {
    /// Creates a new [`AppState`] starting with zero desktop windows (XSOverlay-style idle start).
    #[must_use]
    pub fn new(config: AppConfig, monitor_layout: MonitorLayout) -> Self {
        let mut wrist = WristState::default();
        wrist.media_open = config.wrist.media_player_visible;
        wrist.media_dirty = wrist.media_open;
        Self {
            config,
            last_external_config: config,
            monitor_layout,
            windows: [None; MAX_DESKTOP_WINDOWS],
            popover: DesktopBarPopover::None,
            gather_active: false,
            focused_window: None,
            mode: InteractionMode::Hidden,
            desktop_visible: false,
            keyboard_visible: false,
            keyboard_pose: Affine3A::IDENTITY,
            windows_layout_dirty: false,
            active_hand: Hand::Right,
            prev_left: [false; 5],
            prev_right: [false; 5],
            prev_trigger_down: [false; 2],
            prev_actions_sampled: [true, true],
            trigger_rearm: [false; 2],
            grab_rearm: [false; 2],
            grab_scale_rearm: false,
            pointer: PointerState::default(),
            keyboard: KeyboardState::default(),
            wrist,
            settings: SettingsState::default(),
            pointer_filters: [PointerFilter::default(); 2],
            filtered_rays: [None; 2],
            last_high_priority: false,
            high_priority_hands: [false; 2],
            last_laser_visible: [false; 2],
        }
    }

    /// Returns the effective runtime configuration (including wrist quick-settings edits).
    #[must_use]
    pub const fn effective_config(&self) -> &AppConfig {
        &self.config
    }

    /// Returns the total number of currently created desktop windows (`0..=8`).
    #[must_use]
    pub fn window_count(&self) -> usize {
        self.windows.iter().filter(|w| w.is_some()).count()
    }

    /// Returns the number of currently visible desktop windows (`0` when desktop is hidden).
    #[must_use]
    pub fn visible_window_count(&self) -> usize {
        if self.desktop_visible {
            self.window_count()
        } else {
            0
        }
    }

    /// Returns `true` when another desktop window can be added (`window_count() < 8`).
    #[must_use]
    pub fn can_add_window(&self) -> bool {
        self.window_count() < MAX_DESKTOP_WINDOWS
    }

    /// Returns a reference to the desktop window with `id`, if present.
    #[must_use]
    pub fn window(&self, id: WindowId) -> Option<&DesktopWindowState> {
        self.windows.get(id as usize).and_then(Option::as_ref)
    }

    /// Returns a mutable reference to the desktop window with `id`, if present.
    #[must_use]
    pub fn window_mut(&mut self, id: WindowId) -> Option<&mut DesktopWindowState> {
        self.windows.get_mut(id as usize).and_then(Option::as_mut)
    }

    /// Returns `true` when at least one desktop window is visible.
    #[must_use]
    pub fn is_desktop_visible(&self) -> bool {
        self.visible_window_count() > 0
    }

    /// Returns `true` when the settings popover is currently open for `id`.
    #[must_use]
    pub fn is_settings_open(&self, id: WindowId) -> bool {
        self.popover == DesktopBarPopover::WindowSettings(id)
    }

    /// Returns `true` when window `id` exists and is individually locked.
    #[must_use]
    pub fn is_window_locked(&self, id: WindowId) -> bool {
        self.window(id).is_some_and(|w| w.locked)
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
