use glam::Affine3A;

use crate::commands::{AppCommand, CommandBuffer};
use crate::math::{self, RayHit};
use crate::types::{ControllerSample, DeviceRole, FrameInput, Hand, OverlayId, WristButtonAction};
use crate::wrist::{self, WRIST_ASPECT_RATIO};

use super::{AppState, InteractionMode};

fn hand_role(hand: Hand) -> DeviceRole {
    match hand {
        Hand::Left => DeviceRole::LeftController,
        Hand::Right => DeviceRole::RightController,
    }
}

/// Updates wrist visibility, tracked-device transform, and returns opposite-hand hit if intersecting.
pub(super) fn update_wrist_and_raycast(
    state: &mut AppState,
    input: &FrameInput,
    out: &mut CommandBuffer,
) -> Option<(Hand, RayHit)> {
    let wrist_hand = state.config.wrist.hand;
    let attached = state.controller(input, wrist_hand);
    let hmd_pos = glam::Vec3::from(input.hmd_pose.translation);

    let (next_visible, wrist_world) = if attached.valid && state.config.wrist.enabled {
        let world = wrist::wrist_world_transform(attached.pose, &state.config.wrist);
        let vis = wrist::update_wrist_visibility(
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
        out.push(AppCommand::SetOverlayVisible {
            target: OverlayId::Wrist,
            visible: next_visible,
        });
        if next_visible {
            state.wrist.dirty = true;
            state.wrist.last_rel_transform = None;
        } else {
            state.wrist.hovered_btn = None;
            state.wrist.pressed_btn = None;
        }
    }

    if !next_visible {
        return None;
    }

    let rel = wrist::wrist_relative_transform(&state.config.wrist);
    if state.wrist.last_rel_transform != Some(rel) || state.wrist.last_hand != Some(wrist_hand) {
        state.wrist.last_rel_transform = Some(rel);
        state.wrist.last_hand = Some(wrist_hand);
        out.push(AppCommand::SetOverlayTransformTrackedDevice {
            target: OverlayId::Wrist,
            role: hand_role(wrist_hand),
            transform: rel,
        });
        out.push(AppCommand::SetOverlayWidth {
            target: OverlayId::Wrist,
            width_meters: state.config.wrist.width_meters,
        });
        state.wrist.dirty = true;
    }

    let now_sec = input.now_ms / 1000;
    if state.wrist.last_clock_sec != Some(now_sec) {
        state.wrist.last_clock_sec = Some(now_sec);
        state.wrist.dirty = true;
    }
    if state.wrist.last_batteries != input.batteries {
        state.wrist.last_batteries = input.batteries;
        state.wrist.dirty = true;
    }

    let opp_hand = wrist_hand.other();
    let opp = state.controller(input, opp_hand);
    if !opp.valid {
        return None;
    }
    let world = wrist_world?;
    let (origin, dir) = math::controller_ray(opp.pose);
    let w = state.config.wrist.width_meters;
    let h = w / WRIST_ASPECT_RATIO;
    math::ray_intersect_overlay(origin, dir, world, w, h).map(|hit| (opp_hand, hit))
}

/// Processes pointer hover/click on the wrist watch overlay while isolating OS input.
pub(super) fn step_wrist_interaction(
    state: &mut AppState,
    opp_hand: Hand,
    hit: RayHit,
    ctrl: &ControllerSample,
    hmd_pose: Affine3A,
    out: &mut CommandBuffer,
) {
    let hovered = wrist::hit_test_wrist_button(hit.uv, state.wrist.quick_settings_open);
    let mut pressed = match state.mode {
        InteractionMode::WristInteracting { pressed_btn, .. } => pressed_btn,
        _ => None,
    };

    if pressed.is_none() && ctrl.trigger_value >= state.config.input.trigger_press_threshold {
        pressed = hovered;
    } else if pressed.is_some()
        && ctrl.trigger_value <= state.config.input.trigger_release_threshold
        && let Some(action) = pressed.take()
        && hovered == Some(action)
    {
        execute_wrist_action(state, action, hmd_pose, out);
    }

    if state.wrist.hovered_btn != hovered || state.wrist.pressed_btn != pressed {
        state.wrist.hovered_btn = hovered;
        state.wrist.pressed_btn = pressed;
        state.wrist.dirty = true;
    }
    state.mode = InteractionMode::WristInteracting {
        hand: opp_hand,
        hovered_btn: hovered,
        pressed_btn: pressed,
    };
}

/// Flushes a pending `RedrawWristUi` command when wrist state is dirty and visible.
pub(super) fn flush_wrist_redraw(state: &mut AppState, out: &mut CommandBuffer) {
    if state.wrist.visible && state.wrist.dirty {
        state.wrist.dirty = false;
        out.push(AppCommand::RedrawWristUi);
    }
}

fn execute_wrist_action(
    state: &mut AppState,
    action: WristButtonAction,
    hmd_pose: Affine3A,
    out: &mut CommandBuffer,
) {
    match action {
        WristButtonAction::ToggleDesktop => {
            state.set_desktop_visible(!state.desktop_visible, out);
        }
        WristButtonAction::SwitchMonitor => state.cycle_monitor(out),
        WristButtonAction::ResetPose => state.reset_pose(hmd_pose, out),
        WristButtonAction::ToggleKeyboard => {
            state.set_keyboard_visible(!state.keyboard_visible, out);
        }
        WristButtonAction::ToggleQuickSettings => {
            state.wrist.quick_settings_open = !state.wrist.quick_settings_open;
            state.wrist.dirty = true;
        }
        _ => {
            if wrist::apply_quick_setting(action, &mut state.config) {
                state.wrist.dirty = true;
                out.push(AppCommand::SaveConfigAsync);
                match action {
                    WristButtonAction::AdjustDiagonal(_) => {
                        state.recompute_desktop_size();
                        out.push(AppCommand::SetOverlayWidth {
                            target: OverlayId::Desktop,
                            width_meters: state.desktop_size.0,
                        });
                        state.sync_keyboard_pose(out);
                    }
                    WristButtonAction::AdjustOpacity(_) => {
                        out.push(AppCommand::SetOverlayAlpha {
                            target: OverlayId::Desktop,
                            alpha: state.config.display.opacity,
                        });
                    }
                    WristButtonAction::ToggleKeyboardLayout => {
                        state
                            .keyboard
                            .release_all(state.config.keyboard.layout, out);
                        out.push(AppCommand::SetKeyboardLayout(state.config.keyboard.layout));
                    }
                    _ => {}
                }
            }
        }
    }
}
