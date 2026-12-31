use glam::Vec2;

use crate::commands::{AppCommand, CommandBuffer, emit_haptic};
use crate::desktop_bar::{DESKTOP_BAR_TEX_WIDTH, DESKTOP_BAR_WIDTH_METERS, radial_select_sector};
use crate::math;
use crate::types::{ControllerSample, FrameInput, HapticKind, LaserVisual, OverlayId};

use super::bar_radial::cancel_if_active;
use super::radial_geom::{RadialCtx, hit_from_plane, laser_with_hit};
use super::{AppState, InteractionMode};

pub(super) fn step_open(
    state: &mut AppState,
    input: &FrameInput,
    out: &mut CommandBuffer,
    ctx: &RadialCtx,
    ctrl: &ControllerSample,
    monitor_count: usize,
    released: bool,
) -> LaserVisual {
    let hand = ctx.hand;
    let window_id = ctx.window_id;
    let (origin, dir) = state.hands.controller_ray_for(hand, ctrl);
    let plane_hit = math::ray_intersect_plane(origin, dir, ctx.radial_pose);
    let next_sel = match plane_hit {
        Some((_, local_xy, _, _)) => {
            let px_per_m = DESKTOP_BAR_TEX_WIDTH as f32 / DESKTOP_BAR_WIDTH_METERS;
            let offset_px = Vec2::new(local_xy.x * px_per_m, -local_xy.y * px_per_m);
            radial_select_sector(
                offset_px,
                monitor_count,
                state.config.input.radial_deadzone_px as f32,
                ctx.selected.map(usize::from),
            )
        }
        None => None,
    };
    if released {
        let Some(win) = state.window(window_id).copied() else {
            cancel_if_active(state, window_id, out);
            return LaserVisual::default();
        };
        out.push(AppCommand::SetOverlayTransform {
            target: OverlayId::DesktopBar(window_id),
            transform: win.bar_pose,
        });
        if let Some(w) = state.window_mut(window_id) {
            w.bar.hovered = None;
            w.bar.pressed = None;
            w.bar.dirty = true;
        }
        state.mode = InteractionMode::Idle;
        if let Some(target_idx) = next_sel {
            emit_haptic(state, hand, HapticKind::ButtonConfirm, out);
            if target_idx != win.monitor_idx {
                state.set_window_monitor(window_id, target_idx, out);
            }
        }
        return LaserVisual::default();
    }
    let next_u8 = next_sel.map(|i| i as u8);
    if next_u8 != ctx.selected {
        emit_haptic(state, hand, HapticKind::HoverTick, out);
        if let Some(w) = state.window_mut(window_id) {
            w.bar.dirty = true;
        }
    }
    state.mode = InteractionMode::MonitorRadial {
        hand,
        window_id,
        press_start_ms: ctx.press_start_ms,
        radial_open: true,
        selected: next_u8,
        radial_pose: ctx.radial_pose,
    };
    let hit = plane_hit.map(hit_from_plane);
    laser_with_hit(origin, dir, input, hit)
}
