use domain::{Hand, LaserVisual, Rgba8};

use crate::error::VrResult;
use crate::openvr_capi::VROverlayHandle_t;
use crate::overlay::{
    LASER_DOT_SLOT_INDEX, LASER_LEFT_DOT_SLOT_INDEX, LASER_LEFT_SLOT_INDEX,
    LASER_RIGHT_DOT_SLOT_INDEX, LASER_RIGHT_SLOT_INDEX, LASER_SLOT_INDEX, OverlayManager,
};

const fn hand_slot(hand: Hand) -> usize {
    match hand {
        Hand::Left => 0,
        Hand::Right => 1,
    }
}

impl OverlayManager {
    /// Returns the OpenVR handle for the laser beam overlay of `hand`.
    #[must_use]
    pub const fn laser_handle_for_hand(&self, hand: Hand) -> VROverlayHandle_t {
        match hand {
            Hand::Left => self.handles[LASER_LEFT_SLOT_INDEX],
            Hand::Right => self.handles[LASER_RIGHT_SLOT_INDEX],
        }
    }

    /// Returns the OpenVR handle for the laser hit-point indicator dot overlay of `hand`.
    #[must_use]
    pub const fn laser_dot_handle_for_hand(&self, hand: Hand) -> VROverlayHandle_t {
        match hand {
            Hand::Left => self.handles[LASER_LEFT_DOT_SLOT_INDEX],
            Hand::Right => self.handles[LASER_RIGHT_DOT_SLOT_INDEX],
        }
    }

    /// Returns the OpenVR handle for the left-hand laser beam overlay.
    #[must_use]
    pub const fn laser_handle(&self) -> VROverlayHandle_t {
        self.handles[LASER_SLOT_INDEX]
    }

    /// Returns the OpenVR handle for the left-hand laser hit-point indicator dot overlay.
    #[must_use]
    pub const fn laser_dot_handle(&self) -> VROverlayHandle_t {
        self.handles[LASER_DOT_SLOT_INDEX]
    }

    /// Replaces both hands' laser beam and hit-dot overlay textures with `color` via `SetOverlayRaw`.
    pub fn set_laser_color(&self, color: Rgba8) -> VrResult<()> {
        let mut first_err = None;
        for hand in [Hand::Left, Hand::Right] {
            if let Err(err) = unsafe {
                crate::overlay::laser::set_laser_color_textures(
                    self.ctx.overlay_fn(),
                    self.laser_handle_for_hand(hand),
                    self.laser_dot_handle_for_hand(hand),
                    color,
                )
            } && first_err.is_none()
            {
                first_err = Some(err);
            }
        }
        match first_err {
            Some(err) => Err(err),
            None => Ok(()),
        }
    }

    /// Updates the left-hand rigid laser beam quad and hit indicator dot from [`LaserVisual`].
    pub fn update_laser(&self, visual: &LaserVisual) -> VrResult<()> {
        self.update_laser_with_beam(visual, true)
    }

    /// Updates the left-hand laser overlays, optionally suppressing the beam quad (`show_beam = false`).
    pub fn update_laser_with_beam(&self, visual: &LaserVisual, show_beam: bool) -> VrResult<()> {
        self.update_laser_for_hand(Hand::Left, visual, show_beam)
    }

    /// Updates `hand`'s rigid laser beam quad and hit indicator dot from [`LaserVisual`].
    pub fn update_laser_for_hand(
        &self,
        hand: Hand,
        visual: &LaserVisual,
        show_beam: bool,
    ) -> VrResult<()> {
        let slot = hand_slot(hand);
        let mut cache = self.laser_vis[slot].get();
        let result = unsafe {
            crate::overlay::laser_visibility::apply_laser_visual_cached_opts(
                self.ctx.overlay_fn(),
                self.laser_handle_for_hand(hand),
                self.laser_dot_handle_for_hand(hand),
                visual,
                show_beam,
                &mut cache,
            )
        };
        self.laser_vis[slot].set(cache);
        result
    }
}
