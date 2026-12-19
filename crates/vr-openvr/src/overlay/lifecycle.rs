use std::ffi::CStr;

use domain::OverlayId;

use crate::error::VrResult;
use crate::openvr_capi::{INVALID_OVERLAY_HANDLE, VR_OVERLAY_FLAG_IS_PREMULTIPLIED};
use crate::overlay::laser::init_laser_overlays;
use crate::overlay::{OverlayManager, raw};

const OVERLAY_SPECS: [(&CStr, &CStr, u32); 6] = [
    (c"vr_overlay.desktop", c"VR Overlay Desktop", 0),
    (c"vr_overlay.desktop_bar", c"VR Overlay Desktop Bar", 1),
    (c"vr_overlay.keyboard", c"VR Overlay Keyboard", 2),
    (c"vr_overlay.wrist", c"VR Overlay Wrist", 3),
    (c"vr_overlay.laser", c"VR Overlay Laser", 4),
    (c"vr_overlay.laser_dot", c"VR Overlay Laser Dot", 5),
];

impl OverlayManager {
    /// Creates all Phase 1 MVP overlays (Desktop, DesktopBar, Keyboard, Wrist, Laser, LaserDot) in hidden state.
    pub fn new(ctx: std::sync::Arc<crate::context::VrContext>) -> VrResult<Self> {
        let mut mgr = Self {
            ctx,
            handles: [INVALID_OVERLAY_HANDLE; 6],
            laser_vis: std::cell::Cell::new(crate::overlay::laser::LaserVisibilityCache::default()),
        };
        let overlay_fn = mgr.ctx.overlay_fn();
        for (i, &(key, name, sort_order)) in OVERLAY_SPECS.iter().enumerate() {
            // SAFETY: `overlay_fn` is valid while `mgr.ctx` is alive.
            let handle = unsafe { raw::create_flat_overlay(overlay_fn, key, name)? };
            mgr.handles[i] = handle;
            unsafe { raw::set_sort_order(overlay_fn, handle, sort_order)? };
        }

        // DesktopBar, Keyboard, and Wrist textures are rendered by `tiny-skia` in premultiplied alpha.
        unsafe {
            for id in [OverlayId::DesktopBar, OverlayId::Keyboard, OverlayId::Wrist] {
                raw::set_flag(
                    overlay_fn,
                    mgr.handle(id),
                    VR_OVERLAY_FLAG_IS_PREMULTIPLIED,
                    true,
                )?;
            }
        }

        // Upload fixed 2-split beam texture (`2 x 4000`, cropped `2 x 2000` -> `4mm x 4.0m`) and hit dot.
        unsafe {
            init_laser_overlays(overlay_fn, mgr.laser_handle(), mgr.laser_dot_handle())?;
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
