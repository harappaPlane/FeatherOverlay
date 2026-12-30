use glam::Affine3A;

use crate::types::{
    DeviceBattery, Hand, MAX_TRACKED_DEVICES, MediaTickState, OverlayId,
    WRIST_BATTERY_VISIBLE_ROWS, WallClockKey, WristButtonAction, WristMediaHit, WristToast,
    WristToastHit, WristView,
};

use super::satellites::SatelliteAnim;
use super::toast_list::WristToastList;

/// Active trigger drag-to-scroll gesture on a wrist satellite.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WristScrollDrag {
    pub hand: Hand,
    pub target: OverlayId,
    pub anchor_px_y: f32,
    pub dragged: bool,
}

/// Stateful tracker for wrist watch visibility, view transitions, satellites, and toasts.
#[derive(Debug, Clone, PartialEq)]
pub struct WristState {
    pub visible: bool,
    pub pending_show: bool,
    pub view: WristView,
    pub hovered_btn: Option<WristButtonAction>,
    pub pressed_btn: Option<WristButtonAction>,
    pub last_clock_key: Option<WallClockKey>,
    pub last_batteries: [DeviceBattery; MAX_TRACKED_DEVICES],
    pub last_hand: Option<Hand>,
    pub last_rel_transform: Option<Affine3A>,
    pub last_width_meters: Option<f32>,
    pub dirty: bool,
    pub media_open: bool,
    pub battery_open: bool,
    pub media_anim: SatelliteAnim,
    pub battery_anim: SatelliteAnim,
    pub toast_anim: SatelliteAnim,
    pub media_dirty: bool,
    pub media_seek_only_dirty: bool,
    pub battery_dirty: bool,
    pub toast_dirty: bool,
    pub media_hovered: Option<WristMediaHit>,
    pub media_pressed: Option<WristMediaHit>,
    pub toast_hovered: Option<WristToastHit>,
    pub toast_pressed: Option<WristToastHit>,
    pub last_media: MediaTickState,
    pub battery_scroll_row: usize,
    pub battery_scroll_accum: f32,
    pub toast_list: WristToastList,
    pub toast_scroll_accum: f32,
    pub scroll_drag: Option<WristScrollDrag>,
    pub hovered_surface: Option<OverlayId>,
    pub last_satellite_rel: [Option<Affine3A>; 3],
    pub last_satellite_width: [Option<f32>; 3],
    pub satellite_pending_show: [bool; 3],
}

impl Default for WristState {
    fn default() -> Self {
        Self {
            visible: false,
            pending_show: false,
            view: WristView::Home,
            hovered_btn: None,
            pressed_btn: None,
            last_clock_key: None,
            last_batteries: [DeviceBattery::default(); MAX_TRACKED_DEVICES],
            last_hand: None,
            last_rel_transform: None,
            last_width_meters: None,
            dirty: true,
            media_open: false,
            battery_open: false,
            media_anim: SatelliteAnim::default(),
            battery_anim: SatelliteAnim::default(),
            toast_anim: SatelliteAnim::default(),
            media_dirty: false,
            media_seek_only_dirty: false,
            battery_dirty: false,
            toast_dirty: false,
            media_hovered: None,
            media_pressed: None,
            toast_hovered: None,
            toast_pressed: None,
            last_media: MediaTickState::default(),
            battery_scroll_row: 0,
            battery_scroll_accum: 0.0,
            toast_list: WristToastList::new(),
            toast_scroll_accum: 0.0,
            scroll_drag: None,
            hovered_surface: None,
            last_satellite_rel: [None; 3],
            last_satellite_width: [None; 3],
            satellite_pending_show: [false; 3],
        }
    }
}

impl WristState {
    pub fn toggle_quick_settings(&mut self) {
        self.view = if self.view == WristView::QuickSettings {
            WristView::Home
        } else {
            WristView::QuickSettings
        };
        self.dirty = true;
    }

    pub fn push_toast(&mut self, toast: WristToast, now_ms: u64) {
        self.toast_list.push_at(toast, now_ms);
        self.toast_dirty = true;
    }

    /// Toggles the media satellite. Returns the new open state.
    pub fn toggle_media_player(&mut self) -> bool {
        self.media_open = !self.media_open;
        self.dirty = true;
        self.media_dirty = true;
        self.media_open
    }

    /// Toggles the battery detail satellite. Returns the new open state.
    pub fn toggle_battery_detail(&mut self) -> bool {
        self.battery_open = !self.battery_open;
        self.dirty = true;
        self.battery_dirty = true;
        self.battery_open
    }

    #[must_use]
    pub fn present_battery_count(&self) -> usize {
        self.last_batteries.iter().filter(|b| b.present).count()
    }

    #[must_use]
    pub fn battery_max_scroll_row(&self) -> usize {
        self.present_battery_count()
            .div_ceil(2)
            .saturating_sub(WRIST_BATTERY_VISIBLE_ROWS)
    }

    pub fn clamp_battery_scroll(&mut self) {
        let max = self.battery_max_scroll_row();
        if self.battery_scroll_row > max {
            self.battery_scroll_row = max;
        }
    }

    pub fn on_became_visible(&mut self, _now_ms: u64) {
        self.dirty = true;
        if !self.toast_list.is_empty() {
            self.toast_dirty = true;
        }
    }
}
