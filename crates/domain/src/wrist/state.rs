use glam::Affine3A;

use crate::types::{DeviceBattery, Hand, MAX_TRACKED_DEVICES, WallClockKey, WristToast, WristView};

pub const BATTERY_DETAIL_AUTO_CLOSE_MS: u64 = 10_000;
pub const WRIST_TOAST_DURATION_MS: u64 = 6_000;

/// Stateful tracker for wrist watch visibility, view transitions, and toast timers.
#[derive(Debug, Clone, PartialEq)]
pub struct WristState {
    pub visible: bool,
    pub pending_show: bool,
    pub view: WristView,
    pub detail_opened_at_ms: Option<u64>,
    pub hovered_btn: Option<crate::types::WristButtonAction>,
    pub pressed_btn: Option<crate::types::WristButtonAction>,
    pub last_clock_key: Option<WallClockKey>,
    pub pending_toast: Option<WristToast>,
    pub active_toast_started_ms: Option<u64>,
    pub last_batteries: [DeviceBattery; MAX_TRACKED_DEVICES],
    pub last_hand: Option<Hand>,
    pub last_rel_transform: Option<Affine3A>,
    pub last_width_meters: Option<f32>,
    pub dirty: bool,
}

impl Default for WristState {
    fn default() -> Self {
        Self {
            visible: false,
            pending_show: false,
            view: WristView::Home,
            detail_opened_at_ms: None,
            hovered_btn: None,
            pressed_btn: None,
            last_clock_key: None,
            pending_toast: None,
            active_toast_started_ms: None,
            last_batteries: [DeviceBattery::default(); MAX_TRACKED_DEVICES],
            last_hand: None,
            last_rel_transform: None,
            last_width_meters: None,
            dirty: true,
        }
    }
}

impl WristState {
    pub fn open_battery_detail(&mut self, now_ms: u64) {
        self.view = WristView::BatteryDetail;
        self.detail_opened_at_ms = Some(now_ms);
        self.hovered_btn = None;
        self.pressed_btn = None;
        self.dirty = true;
    }

    pub fn close_battery_detail(&mut self) {
        if self.view != WristView::Home || self.detail_opened_at_ms.is_some() {
            self.view = WristView::Home;
            self.detail_opened_at_ms = None;
            self.hovered_btn = None;
            self.pressed_btn = None;
            self.dirty = true;
        }
    }

    pub fn toggle_quick_settings(&mut self) {
        self.view = if self.view == WristView::QuickSettings {
            WristView::Home
        } else {
            WristView::QuickSettings
        };
        self.detail_opened_at_ms = None;
        self.dirty = true;
    }

    pub fn push_toast(&mut self, toast: WristToast, now_ms: u64) {
        self.pending_toast = Some(toast);
        if self.visible {
            self.active_toast_started_ms = Some(now_ms);
            self.dirty = true;
        } else {
            self.active_toast_started_ms = None;
        }
    }

    pub fn on_became_visible(&mut self, now_ms: u64) {
        if self.pending_toast.is_some() && self.active_toast_started_ms.is_none() {
            self.active_toast_started_ms = Some(now_ms);
        }
        self.dirty = true;
    }

    #[must_use]
    pub fn active_toast(&self) -> Option<WristToast> {
        if self.active_toast_started_ms.is_some() {
            self.pending_toast
        } else {
            None
        }
    }

    pub fn tick_timers(&mut self, now_ms: u64) {
        if self.view == WristView::BatteryDetail
            && let Some(opened) = self.detail_opened_at_ms
            && now_ms.saturating_sub(opened) >= BATTERY_DETAIL_AUTO_CLOSE_MS
        {
            self.view = WristView::Home;
            self.detail_opened_at_ms = None;
            self.hovered_btn = None;
            self.pressed_btn = None;
            self.dirty = true;
        }
        if let Some(started) = self.active_toast_started_ms
            && now_ms.saturating_sub(started) >= WRIST_TOAST_DURATION_MS
        {
            self.pending_toast = None;
            self.active_toast_started_ms = None;
            self.dirty = true;
        }
    }
}
