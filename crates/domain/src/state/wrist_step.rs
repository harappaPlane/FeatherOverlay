use glam::Vec3;

use crate::commands::{AppCommand, CommandBuffer, emit_notification_haptic};
use crate::math::RayHit;
use crate::types::{
    DeviceRole, FrameInput, Hand, MediaTickState, OverlayId, ToastKind, WallClockKey,
};
use crate::wrist;

use super::wrist_satellite_interact;
use super::{AppState, InteractionMode, wrist_satellite_emit, wrist_satellites};

pub(super) fn hand_role(hand: Hand) -> DeviceRole {
    match hand {
        Hand::Left => DeviceRole::LeftController,
        Hand::Right => DeviceRole::RightController,
    }
}

fn track_media_state(state: &mut AppState, media: MediaTickState) {
    let last = state.wrist.last_media;
    if media.generation != last.generation
        || media.has_session != last.has_session
        || media.is_playing != last.is_playing
        || media.can_seek != last.can_seek
        || media.duration_secs != last.duration_secs
    {
        state.wrist.media_dirty = true;
        state.wrist.media_seek_only_dirty = false;
        state.wrist.last_media = media;
    } else if media.position_secs != last.position_secs {
        state.wrist.media_seek_only_dirty = true;
        state.wrist.last_media = media;
    }
}

/// Updates wrist visibility, tracked-device transform, satellites, and returns
/// the closest opposite-hand hit among Wrist and active satellites.
pub(super) fn update_wrist_and_raycast(
    state: &mut AppState,
    input: &FrameInput,
    wall_clock: Option<WallClockKey>,
    out: &mut CommandBuffer,
) -> Option<(Hand, OverlayId, RayHit)> {
    let wrist_hand = state.config.wrist.hand;
    let attached = state.controller(input, wrist_hand);
    let hmd_pos = Vec3::from(input.hmd_pose.translation);

    let force_visible = matches!(
        state.mode,
        InteractionMode::Grabbing {
            target: OverlayId::Wrist,
            ..
        }
    );
    let (next_visible, wrist_world) = if attached.valid && state.config.wrist.enabled {
        let anchor = attached.wrist_anchor_pose();
        let world = wrist::wrist_world_transform(anchor, &state.config.wrist);
        let vis = force_visible
            || wrist::update_wrist_visibility(
                state.wrist.visible,
                world,
                hmd_pos,
                &state.config.wrist,
            );
        (vis, Some(world))
    } else {
        (false, None)
    };

    if next_visible != state.wrist.visible {
        state.wrist.visible = next_visible;
        if next_visible {
            state.wrist.pending_show = true;
            state.wrist.dirty = true;
            state.wrist.last_rel_transform = None;
            state.wrist.last_width_meters = None;
            state.wrist.on_became_visible(input.now_ms);
        } else {
            state.wrist.pending_show = false;
            state.wrist.hovered_btn = None;
            state.wrist.pressed_btn = None;
            out.push(AppCommand::SetOverlayVisible {
                target: OverlayId::Wrist,
                visible: false,
            });
            wrist_satellites::reset_on_wrist_hidden(state, out);
        }
    }
    if let Some(toast) = input.incoming_toast {
        match toast.kind {
            ToastKind::Windows { .. } => {
                if state.config.notifications.enabled {
                    state.wrist.push_toast(toast, input.now_ms);
                    emit_notification_haptic(state, wrist_hand, out);
                }
            }
            _ => state.wrist.push_toast(toast, input.now_ms),
        }
    }
    if let Some(os_id) = input.removed_os_toast_id
        && state.wrist.toast_list.remove_by_os_id(os_id)
    {
        state.wrist.toast_dirty = true;
    }
    track_media_state(state, input.media);

    if !next_visible {
        return None;
    }

    let rel = wrist::wrist_relative_transform(&state.config.wrist);
    let hand_changed = state.wrist.last_hand != Some(wrist_hand);
    if state.wrist.last_rel_transform != Some(rel) || hand_changed {
        state.wrist.last_rel_transform = Some(rel);
        state.wrist.last_hand = Some(wrist_hand);
        if hand_changed {
            state.wrist.last_satellite_rel = [None; 3];
        }
        out.push(AppCommand::SetOverlayTransformTrackedDevice {
            target: OverlayId::Wrist,
            role: hand_role(wrist_hand),
            transform: rel,
        });
        state.wrist.dirty = true;
    }

    let width = state.config.wrist.width_meters;
    if state
        .wrist
        .last_width_meters
        .is_none_or(|prev| (prev - width).abs() > 1e-5)
    {
        state.wrist.last_width_meters = Some(width);
        out.push(AppCommand::SetOverlayWidth {
            target: OverlayId::Wrist,
            width_meters: width,
        });
    }

    if let Some(clock) = wall_clock
        && state.wrist.last_clock_key != Some(clock)
    {
        state.wrist.last_clock_key = Some(clock);
        state.wrist.dirty = true;
        if !state.wrist.toast_list.is_empty() {
            state.wrist.toast_dirty = true;
        }
    }
    if wrist::batteries_changed(&state.wrist.last_batteries, &input.batteries) {
        state.wrist.last_batteries = input.batteries;
        state.wrist.clamp_battery_scroll();
        state.wrist.dirty = true;
        state.wrist.battery_dirty = true;
    }

    wrist_satellites::step_wrist_satellites(state, wrist_hand, rel, width, input.dt_secs, out);

    let opp_hand = wrist_hand.other();
    let opp = state.controller(input, opp_hand);
    if !opp.valid {
        return None;
    }
    let world = wrist_world?;
    let (origin, dir) = state.hands.controller_ray_for(opp_hand, opp);
    super::wrist_raycast::raycast_wrist_surfaces(state, opp_hand, origin, dir, world)
}

/// Clears residual hover/press state when wrist interaction is not active this tick.
pub(super) fn clear_wrist_interaction(state: &mut AppState) {
    wrist_satellite_interact::clear_all_wrist_hover(state);
}

/// Flushes pending wrist and satellite redraw/visibility commands.
pub(super) fn flush_wrist_redraw(state: &mut AppState, out: &mut CommandBuffer) {
    if state.wrist.visible && state.wrist.dirty {
        state.wrist.dirty = false;
        out.push(AppCommand::RedrawWristUi);
    }
    wrist_satellite_emit::flush_satellite_redraws(state, out);
    if state.wrist.visible && state.wrist.pending_show {
        state.wrist.pending_show = false;
        out.push(AppCommand::SetOverlayVisible {
            target: OverlayId::Wrist,
            visible: true,
        });
    }
}
