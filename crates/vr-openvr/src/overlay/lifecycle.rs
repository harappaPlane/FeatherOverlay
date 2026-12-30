use std::ffi::CStr;

use domain::{MAX_DESKTOP_WINDOWS, OverlayId};

use crate::error::VrResult;
use crate::openvr_capi::{INVALID_OVERLAY_HANDLE, VR_OVERLAY_FLAG_IS_PREMULTIPLIED};
use crate::overlay::laser::init_laser_overlays;
use crate::overlay::{OverlayManager, raw};

/// Total number of managed OpenVR overlay slots: `Desktop(0..8)` + `DesktopBar(0..8)`
/// + `Keyboard` + `Wrist` + 3 wrist satellites + `Settings` + Left/Right `(Laser, LaserDot)`.
pub const OVERLAY_SLOT_COUNT: usize = MAX_DESKTOP_WINDOWS * 2 + 10;
/// Number of non-laser content overlay slots (`Desktop(0..8)`, `DesktopBar(0..8)`,
/// `Keyboard`, `Wrist`, `WristMedia`, `WristBattery`, `WristToast`, `Settings`).
pub const CONTENT_OVERLAY_COUNT: usize = MAX_DESKTOP_WINDOWS * 2 + 6;
/// Slot index of the left-hand laser beam overlay inside [`OverlayManager`].
pub const LASER_LEFT_SLOT_INDEX: usize = MAX_DESKTOP_WINDOWS * 2 + 6;
/// Slot index of the left-hand laser hit-point dot overlay inside [`OverlayManager`].
pub const LASER_LEFT_DOT_SLOT_INDEX: usize = MAX_DESKTOP_WINDOWS * 2 + 7;
/// Slot index of the right-hand laser beam overlay inside [`OverlayManager`].
pub const LASER_RIGHT_SLOT_INDEX: usize = MAX_DESKTOP_WINDOWS * 2 + 8;
/// Slot index of the right-hand laser hit-point dot overlay inside [`OverlayManager`].
pub const LASER_RIGHT_DOT_SLOT_INDEX: usize = MAX_DESKTOP_WINDOWS * 2 + 9;
/// Slot index alias for the left-hand laser beam overlay.
pub const LASER_SLOT_INDEX: usize = LASER_LEFT_SLOT_INDEX;
/// Slot index alias for the left-hand laser hit-point dot overlay.
pub const LASER_DOT_SLOT_INDEX: usize = LASER_LEFT_DOT_SLOT_INDEX;

const _: () = assert!(MAX_DESKTOP_WINDOWS == 8);
const _: () = assert!(OVERLAY_SLOT_COUNT == 26);

const OVERLAY_SPECS: [(&CStr, &CStr, u32); OVERLAY_SLOT_COUNT] = [
    (c"vr_overlay.desktop.0", c"VR Overlay Desktop 0", 0),
    (c"vr_overlay.desktop.1", c"VR Overlay Desktop 1", 1),
    (c"vr_overlay.desktop.2", c"VR Overlay Desktop 2", 2),
    (c"vr_overlay.desktop.3", c"VR Overlay Desktop 3", 3),
    (c"vr_overlay.desktop.4", c"VR Overlay Desktop 4", 4),
    (c"vr_overlay.desktop.5", c"VR Overlay Desktop 5", 5),
    (c"vr_overlay.desktop.6", c"VR Overlay Desktop 6", 6),
    (c"vr_overlay.desktop.7", c"VR Overlay Desktop 7", 7),
    (c"vr_overlay.desktop_bar.0", c"VR Overlay Desktop Bar 0", 8),
    (c"vr_overlay.desktop_bar.1", c"VR Overlay Desktop Bar 1", 9),
    (c"vr_overlay.desktop_bar.2", c"VR Overlay Desktop Bar 2", 10),
    (c"vr_overlay.desktop_bar.3", c"VR Overlay Desktop Bar 3", 11),
    (c"vr_overlay.desktop_bar.4", c"VR Overlay Desktop Bar 4", 12),
    (c"vr_overlay.desktop_bar.5", c"VR Overlay Desktop Bar 5", 13),
    (c"vr_overlay.desktop_bar.6", c"VR Overlay Desktop Bar 6", 14),
    (c"vr_overlay.desktop_bar.7", c"VR Overlay Desktop Bar 7", 15),
    (c"vr_overlay.keyboard", c"VR Overlay Keyboard", 16),
    (c"vr_overlay.wrist", c"VR Overlay Wrist", 17),
    (c"vr_overlay.wrist_media", c"VR Overlay Wrist Media", 18),
    (c"vr_overlay.wrist_battery", c"VR Overlay Wrist Battery", 19),
    (c"vr_overlay.wrist_toast", c"VR Overlay Wrist Toast", 20),
    (c"vr_overlay.settings", c"VR Overlay Settings", 21),
    (c"vr_overlay.laser.left", c"VR Overlay Laser Left", 22),
    (
        c"vr_overlay.laser_dot.left",
        c"VR Overlay Laser Dot Left",
        23,
    ),
    (c"vr_overlay.laser.right", c"VR Overlay Laser Right", 24),
    (
        c"vr_overlay.laser_dot.right",
        c"VR Overlay Laser Dot Right",
        25,
    ),
];

/// Maps a logical [`OverlayId`] to its handle array index (`0..22`), returning `None`
/// when `WindowId >= MAX_DESKTOP_WINDOWS`.
#[must_use]
pub const fn overlay_slot_index(id: OverlayId) -> Option<usize> {
    match id {
        OverlayId::Desktop(wid) => {
            let idx = wid as usize;
            if idx < MAX_DESKTOP_WINDOWS {
                Some(idx)
            } else {
                None
            }
        }
        OverlayId::DesktopBar(wid) => {
            let idx = wid as usize;
            if idx < MAX_DESKTOP_WINDOWS {
                Some(MAX_DESKTOP_WINDOWS + idx)
            } else {
                None
            }
        }
        OverlayId::Keyboard => Some(MAX_DESKTOP_WINDOWS * 2),
        OverlayId::Wrist => Some(MAX_DESKTOP_WINDOWS * 2 + 1),
        OverlayId::WristMedia => Some(MAX_DESKTOP_WINDOWS * 2 + 2),
        OverlayId::WristBattery => Some(MAX_DESKTOP_WINDOWS * 2 + 3),
        OverlayId::WristToast => Some(MAX_DESKTOP_WINDOWS * 2 + 4),
        OverlayId::Settings => Some(MAX_DESKTOP_WINDOWS * 2 + 5),
    }
}

/// Returns `true` for UI overlays rendered in premultiplied alpha (`DesktopBar(0..8)`,
/// `Keyboard`, `Wrist`, `WristMedia`, `WristBattery`, `WristToast`, `Settings`).
#[must_use]
pub const fn is_premultiplied_overlay(id: OverlayId) -> bool {
    match id {
        OverlayId::DesktopBar(wid) => (wid as usize) < MAX_DESKTOP_WINDOWS,
        OverlayId::Keyboard
        | OverlayId::Wrist
        | OverlayId::WristMedia
        | OverlayId::WristBattery
        | OverlayId::WristToast
        | OverlayId::Settings => true,
        OverlayId::Desktop(_) => false,
    }
}

/// Returns all 22 logical content overlay IDs (`Desktop(0..8)`, `DesktopBar(0..8)`,
/// `Keyboard`, `Wrist`, `WristMedia`, `WristBattery`, `WristToast`, `Settings`).
#[must_use]
pub const fn content_overlay_ids() -> [OverlayId; CONTENT_OVERLAY_COUNT] {
    [
        OverlayId::Desktop(0),
        OverlayId::Desktop(1),
        OverlayId::Desktop(2),
        OverlayId::Desktop(3),
        OverlayId::Desktop(4),
        OverlayId::Desktop(5),
        OverlayId::Desktop(6),
        OverlayId::Desktop(7),
        OverlayId::DesktopBar(0),
        OverlayId::DesktopBar(1),
        OverlayId::DesktopBar(2),
        OverlayId::DesktopBar(3),
        OverlayId::DesktopBar(4),
        OverlayId::DesktopBar(5),
        OverlayId::DesktopBar(6),
        OverlayId::DesktopBar(7),
        OverlayId::Keyboard,
        OverlayId::Wrist,
        OverlayId::WristMedia,
        OverlayId::WristBattery,
        OverlayId::WristToast,
        OverlayId::Settings,
    ]
}

impl OverlayManager {
    /// Creates all 26 flat overlays (`Desktop(0..8)`, `DesktopBar(0..8)`, `Keyboard`, `Wrist`,
    /// `WristMedia`, `WristBattery`, `WristToast`, `Settings`, Left/Right `Laser` and `LaserDot`)
    /// in hidden state and configures premultiplied flags and laser textures.
    pub fn new(ctx: std::sync::Arc<crate::context::VrContext>) -> VrResult<Self> {
        let mut mgr = Self {
            ctx,
            handles: [INVALID_OVERLAY_HANDLE; OVERLAY_SLOT_COUNT],
            laser_vis: [
                std::cell::Cell::new(crate::overlay::laser::LaserVisibilityCache::default()),
                std::cell::Cell::new(crate::overlay::laser::LaserVisibilityCache::default()),
            ],
        };
        let overlay_fn = mgr.ctx.overlay_fn();
        for (i, &(key, name, sort_order)) in OVERLAY_SPECS.iter().enumerate() {
            // SAFETY: `overlay_fn` is valid while `mgr.ctx` is alive.
            let handle = unsafe { raw::create_flat_overlay(overlay_fn, key, name)? };
            mgr.handles[i] = handle;
            unsafe { raw::set_sort_order(overlay_fn, handle, sort_order)? };
        }

        // DesktopBar(0..8), Keyboard, Wrist, and Wrist satellites are rendered by `tiny-skia`
        // in premultiplied alpha.
        for id in content_overlay_ids() {
            if is_premultiplied_overlay(id) {
                let handle = mgr.try_handle(id)?;
                unsafe {
                    raw::set_flag(overlay_fn, handle, VR_OVERLAY_FLAG_IS_PREMULTIPLIED, true)?;
                }
            }
        }

        // Upload fixed 2-split beam texture (`2 x 4000`, cropped `2 x 2000` -> `4mm x 4.0m`) and
        // hit dot for both hands with identical theme color and opacity.
        for hand in [domain::Hand::Left, domain::Hand::Right] {
            unsafe {
                init_laser_overlays(
                    overlay_fn,
                    mgr.laser_handle_for_hand(hand),
                    mgr.laser_dot_handle_for_hand(hand),
                )?;
            }
        }
        Ok(mgr)
    }
}

impl Drop for OverlayManager {
    fn drop(&mut self) {
        let overlay_fn = self.ctx.overlay_fn();
        for &h in self.handles.iter().rev() {
            // SAFETY: `self.ctx` is dropped after `Drop::drop` completes.
            unsafe { raw::destroy_if_valid(overlay_fn, h) };
        }
    }
}
