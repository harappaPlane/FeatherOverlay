use domain::AppCommand::SetOverlayWidth;
use domain::{AppConfig, AppState, CommandBuffer, ControllerSample, InteractionMode, OverlayId};
use glam::{Vec2, Vec3};

use super::zero_alloc_grab_scale::step;
use super::zero_alloc_sim::Fired;
use super::{aim_at_keyboard_key, aim_at_wrist_uv, ray_missing_all};

pub(super) fn run_keyboard_cycle(
    state: &mut AppState,
    cfg: &AppConfig,
    cmds: &mut CommandBuffer,
    wrist_left: ControllerSample,
    now_ms: &mut u64,
    fired: &mut Fired,
) {
    let old_width = state.config.keyboard.width_meters;
    let toggle = ControllerSample {
        valid: true,
        toggle_keyboard: true,
        ..Default::default()
    };
    step(state, cfg, cmds, wrist_left, toggle, now_ms);
    assert!(state.keyboard_visible);
    step(
        state,
        cfg,
        cmds,
        wrist_left,
        ControllerSample::default(),
        now_ms,
    );
    let mut right = aim_at_keyboard_key(state, state.config.keyboard.layout, "a");
    right.grab_pressed = true;
    step(state, cfg, cmds, wrist_left, right, now_ms);
    assert!(matches!(
        state.mode,
        InteractionMode::Grabbing {
            target: OverlayId::Keyboard,
            scale: None,
            ..
        }
    ));
    right.trigger_value = 0.9;
    step(state, cfg, cmds, wrist_left, right, now_ms);
    assert!(matches!(
        state.mode,
        InteractionMode::Grabbing {
            target: OverlayId::Keyboard,
            scale: Some(_),
            ..
        }
    ));
    let start_pos = Vec3::from(right.pose.translation);
    let kb_pos = state.keyboard_pose.translation;
    let axis = (Vec3::from(kb_pos) - start_pos).normalize();
    right.pose.translation = (start_pos + axis * 0.1).into();
    step(state, cfg, cmds, wrist_left, right, now_ms);
    let scaled = cmds.iter().any(|c| {
        matches!(
            c,
            SetOverlayWidth {
                target: OverlayId::Keyboard,
                ..
            }
        )
    }) && (state.config.keyboard.width_meters - old_width).abs() > 1e-5;
    assert!(scaled, "keyboard grab scale must emit width and resize");
    if scaled {
        fired.grab_scale_keyboard += 1;
    }
    right.trigger_value = 0.0;
    step(state, cfg, cmds, wrist_left, right, now_ms);
    assert!(matches!(
        state.mode,
        InteractionMode::Grabbing {
            target: OverlayId::Keyboard,
            scale: None,
            ..
        }
    ));
    right.grab_pressed = false;
    step(state, cfg, cmds, wrist_left, right, now_ms);
    assert_eq!(state.mode, InteractionMode::Idle);
    step(state, cfg, cmds, wrist_left, toggle, now_ms);
    assert!(!state.keyboard_visible);
    step(
        state,
        cfg,
        cmds,
        wrist_left,
        ControllerSample::default(),
        now_ms,
    );
    state.config.keyboard.width_meters = old_width;
}

pub(super) fn run_wrist_cycle(
    state: &mut AppState,
    cfg: &AppConfig,
    cmds: &mut CommandBuffer,
    wrist_left: ControllerSample,
    now_ms: &mut u64,
    fired: &mut Fired,
) {
    let old_width = state.config.wrist.width_meters;
    let anchor = wrist_left.wrist_anchor_pose();
    let wrist_world = domain::wrist::wrist_world_transform(anchor, &state.config.wrist);
    let mut right = aim_at_wrist_uv(wrist_world, &state.config, Vec2::new(0.5, 0.5));
    right.grab_pressed = true;
    step(state, cfg, cmds, wrist_left, right, now_ms);
    assert!(matches!(
        state.mode,
        InteractionMode::Grabbing {
            target: OverlayId::Wrist,
            scale: None,
            ..
        }
    ));
    right.trigger_value = 0.9;
    step(state, cfg, cmds, wrist_left, right, now_ms);
    assert!(matches!(
        state.mode,
        InteractionMode::Grabbing {
            target: OverlayId::Wrist,
            scale: Some(_),
            ..
        }
    ));
    let start_local = anchor
        .inverse()
        .transform_point3(Vec3::from(right.pose.translation));
    let w = &state.config.wrist;
    let overlay_local = Vec3::new(w.offset_x, w.offset_y, w.offset_z);
    let axis_local = (overlay_local - start_local).normalize();
    let world = anchor.transform_point3(start_local + axis_local * 0.1);
    right.pose.translation = world.into();
    step(state, cfg, cmds, wrist_left, right, now_ms);
    let scaled = cmds.iter().any(|c| {
        matches!(
            c,
            SetOverlayWidth {
                target: OverlayId::Wrist,
                ..
            }
        )
    }) && (state.config.wrist.width_meters - old_width).abs() > 1e-5;
    assert!(scaled, "wrist grab scale must emit width and resize");
    if scaled {
        fired.grab_scale_wrist += 1;
    }
    right.trigger_value = 0.0;
    step(state, cfg, cmds, wrist_left, right, now_ms);
    assert!(matches!(
        state.mode,
        InteractionMode::Grabbing {
            target: OverlayId::Wrist,
            scale: None,
            ..
        }
    ));
    right.grab_pressed = false;
    step(state, cfg, cmds, wrist_left, right, now_ms);
    assert_eq!(state.mode, InteractionMode::Idle);
    step(state, cfg, cmds, wrist_left, ray_missing_all(), now_ms);
    state.config.wrist.width_meters = old_width;
    state.wrist.last_width_meters = Some(old_width);
}
