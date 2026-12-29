use glam::Vec3;

use crate::commands::CommandBuffer;
use crate::math::RayHit;
use crate::types::{FrameInput, Hand, LaserVisual, OverlayId};

use super::wrist_satellite_interact;
use super::{AppState, wrist_grab, wrist_interact, wrist_toast_interact};

/// Handles a wrist/satellite hit tick: clears keyboard hover, steps interaction, computes laser.
#[allow(clippy::too_many_arguments)]
pub(super) fn step_wrist_hit(
    state: &mut AppState,
    opp_hand: Hand,
    target: OverlayId,
    hit: RayHit,
    input: &FrameInput,
    trigger_rising: bool,
    out: &mut CommandBuffer,
) -> LaserVisual {
    let opp = *state.controller(input, opp_hand);
    state.pointer.scroll_accum = 0.0;
    if state.grab_rising(opp_hand, &opp) {
        wrist_grab::start_wrist_grab(state, opp_hand, &opp, input, out);
        return LaserVisual::default();
    }
    let kb_layout = state.keyboard_layout();
    state.keyboard.update_hover(kb_layout, None, out);
    let mut hand_switched = false;
    match target {
        OverlayId::Wrist => {
            wrist_satellite_interact::prepare_wrist_surface(state);
            hand_switched = wrist_interact::step_wrist_interaction(
                state,
                opp_hand,
                hit,
                &opp,
                trigger_rising,
                input.hmd_pose,
                input.now_ms,
                out,
            );
        }
        OverlayId::WristMedia => {
            wrist_satellite_interact::step_media_interaction(
                state,
                opp_hand,
                hit.uv,
                &opp,
                trigger_rising,
                out,
            );
        }
        OverlayId::WristBattery => {
            wrist_satellite_interact::step_battery_interaction(
                state,
                opp_hand,
                hit.uv,
                &opp,
                trigger_rising,
                input.dt_secs,
                out,
            );
        }
        OverlayId::WristToast => {
            wrist_toast_interact::step_toast_interaction(
                state,
                opp_hand,
                hit.uv,
                &opp,
                trigger_rising,
                input.dt_secs,
                out,
            );
        }
        _ => {}
    }
    if hand_switched {
        return LaserVisual::default();
    }
    let (origin, dir) = state.controller_ray_for(opp_hand, &opp);
    crate::math::compute_laser_visual(
        origin,
        dir,
        Vec3::from(input.hmd_pose.translation),
        Some(hit),
    )
}
