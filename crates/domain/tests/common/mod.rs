#![allow(dead_code)]

pub mod bar_sim;
pub mod l1_support;
pub mod sim;
pub mod zero_alloc_base;
pub mod zero_alloc_sim;
pub mod zero_alloc_wrist;

use domain::wrist::wrist_buttons_for_view;
use domain::{
    AppCommand, AppConfig, AppState, ControllerSample, FrameInput, KeyboardLayout,
    KeyboardLayoutKind, MonitorLayout, MonitorRect, WristButtonAction, WristView,
};
use glam::{Affine3A, Vec2, Vec3};

pub fn single_monitor() -> MonitorLayout {
    MonitorLayout::from_monitors(&[MonitorRect {
        left: 0,
        top: 0,
        width: 1920,
        height: 1080,
        is_primary: true,
    }])
}

pub fn dual_monitors() -> MonitorLayout {
    MonitorLayout::from_monitors(&[
        MonitorRect {
            left: 0,
            top: 0,
            width: 1920,
            height: 1080,
            is_primary: true,
        },
        MonitorRect {
            left: 1920,
            top: 0,
            width: 1080,
            height: 1920,
            is_primary: false,
        },
    ])
}

pub fn frame(now_ms: u64, right: ControllerSample) -> FrameInput {
    FrameInput {
        now_ms,
        dt_secs: 1.0 / 90.0,
        hmd_pose: Affine3A::IDENTITY,
        left: ControllerSample::default(),
        right,
        ..Default::default()
    }
}

pub fn wrist_frame(now_ms: u64, left: ControllerSample, right: ControllerSample) -> FrameInput {
    FrameInput {
        now_ms,
        dt_secs: 1.0 / 90.0,
        left,
        right,
        ..Default::default()
    }
}

pub fn ray_aimed_at_desktop(state: &AppState, uv: Vec2) -> ControllerSample {
    let (w, h) = state.desktop_dimensions();
    let local = Vec3::new((uv.x - 0.5) * w, (0.5 - uv.y) * h, 1.0);
    ControllerSample {
        valid: true,
        pose: Affine3A::from_translation(state.desktop_pose.transform_point3(local)),
        ..Default::default()
    }
}

pub fn aim_at_keyboard_key(
    state: &AppState,
    kind: KeyboardLayoutKind,
    label: &str,
) -> ControllerSample {
    let layout = KeyboardLayout::for_preset(kind, state.config.keyboard.size);
    let spec = layout.spec();
    let key = layout
        .keys()
        .iter()
        .find(|k| k.label == label)
        .unwrap_or_else(|| panic!("missing key {label}"));
    let uv = Vec2::new((key.u_min + key.u_max) * 0.5, (key.v_min + key.v_max) * 0.5);
    let w = spec.effective_width_meters(state.config.keyboard.width_meters);
    let h = w / spec.aspect_ratio();
    let (_, rot, _) = state.keyboard_pose.to_scale_rotation_translation();
    let pos =
        state
            .keyboard_pose
            .transform_point3(Vec3::new((uv.x - 0.5) * w, (0.5 - uv.y) * h, 0.5));
    ControllerSample {
        valid: true,
        pose: Affine3A::from_rotation_translation(rot, pos),
        ..Default::default()
    }
}

pub fn wrist_cfg_zero_offset() -> AppConfig {
    let mut cfg = AppConfig::default();
    cfg.input.pointer_smoothing = 0.0;
    cfg.wrist.offset_x = 0.0;
    cfg.wrist.offset_y = 0.0;
    cfg.wrist.offset_z = 0.0;
    cfg.wrist.rotation_x_deg = 0.0;
    cfg
}

pub fn wrist_left_facing_hmd() -> ControllerSample {
    ControllerSample {
        valid: true,
        pose: Affine3A::from_translation(Vec3::new(0.0, 0.0, -0.4)),
        ..Default::default()
    }
}

pub fn ray_missing_all() -> ControllerSample {
    ControllerSample {
        valid: true,
        pose: Affine3A::from_translation(Vec3::new(5.0, 5.0, 0.0)),
        ..Default::default()
    }
}

pub fn aim_at_wrist_uv(wrist_world: Affine3A, cfg: &AppConfig, uv: Vec2) -> ControllerSample {
    let w = cfg.wrist.width_meters;
    let h = w / domain::WRIST_ASPECT_RATIO;
    let (_, rot, _) = wrist_world.to_scale_rotation_translation();
    let pos = wrist_world.transform_point3(Vec3::new((uv.x - 0.5) * w, (0.5 - uv.y) * h, 0.3));
    ControllerSample {
        valid: true,
        pose: Affine3A::from_rotation_translation(rot, pos),
        ..Default::default()
    }
}

pub fn aim_at_wrist_button(
    wrist_world: Affine3A,
    cfg: &AppConfig,
    action: WristButtonAction,
    view: WristView,
) -> ControllerSample {
    let defs = wrist_buttons_for_view(view);
    let btn = defs.iter().find(|b| b.action == action).expect("wrist btn");
    let uv = Vec2::new((btn.u_min + btn.u_max) * 0.5, (btn.v_min + btn.v_max) * 0.5);
    aim_at_wrist_uv(wrist_world, cfg, uv)
}

pub fn tap_wrist_button(
    state: &mut AppState,
    cfg: &AppConfig,
    left: ControllerSample,
    action: WristButtonAction,
    t: &mut u64,
    cmds: &mut domain::CommandBuffer,
) -> Vec<AppCommand> {
    let wrist_world = domain::wrist::wrist_world_transform(left.pose, &cfg.wrist);
    let mut right = aim_at_wrist_button(wrist_world, cfg, action, state.wrist.view);
    let mut recorded = Vec::new();
    for trig in [0.9_f32, 0.0] {
        right.trigger_value = trig;
        *t += 20;
        let input = FrameInput {
            now_ms: *t,
            dt_secs: 1.0 / 90.0,
            left,
            right,
            ..Default::default()
        };
        state.tick(&input, cfg, cmds);
        recorded.extend_from_slice(cmds);
    }
    recorded
}

pub fn tap_keyboard(
    state: &mut AppState,
    cfg: &AppConfig,
    label: &str,
    t: &mut u64,
    cmds: &mut domain::CommandBuffer,
) -> Vec<AppCommand> {
    let mut recorded = Vec::new();
    let mut c = aim_at_keyboard_key(state, cfg.keyboard.layout, label);
    c.trigger_value = 0.9;
    *t += 10;
    state.tick(&frame(*t, c), cfg, cmds);
    recorded.extend_from_slice(cmds);
    c.trigger_value = 0.0;
    *t += 10;
    state.tick(&frame(*t, c), cfg, cmds);
    recorded.extend_from_slice(cmds);
    recorded
}
