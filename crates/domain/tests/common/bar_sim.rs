#![allow(dead_code)]

use domain::{
    AppCommand, AppConfig, AppState, CommandBuffer, ControllerSample, DESKTOP_BAR_ASPECT_RATIO,
    DESKTOP_BAR_TEX_HEIGHT, DESKTOP_BAR_TEX_WIDTH, DESKTOP_BAR_WIDTH_METERS, DesktopBarAction,
    InteractionMode, MonitorLayout, MonitorRect, OverlayId, WindowId, bar_button_px_rect,
    bar_button_px_rect_for, fps_chip_px_rect, new_command_buffer,
};
use glam::{Affine3A, Vec2, Vec3};

use super::{ensure_window_zero, frame, ray_aimed_at_desktop, ray_missing_all};

pub fn px_rect_center_uv(rect: (u32, u32, u32, u32)) -> Vec2 {
    Vec2::new(
        (rect.0 as f32 + rect.2 as f32 * 0.5) / DESKTOP_BAR_TEX_WIDTH as f32,
        (rect.1 as f32 + rect.3 as f32 * 0.5) / DESKTOP_BAR_TEX_HEIGHT as f32,
    )
}

pub fn lock_button_uv() -> Vec2 {
    px_rect_center_uv(bar_button_px_rect(DesktopBarAction::ToggleLock).expect("lock rect"))
}

pub fn settings_button_uv() -> Vec2 {
    px_rect_center_uv(bar_button_px_rect(DesktopBarAction::ToggleSettings).expect("settings rect"))
}

pub fn delete_button_uv() -> Vec2 {
    px_rect_center_uv(bar_button_px_rect(DesktopBarAction::DeleteWindow).expect("delete rect"))
}

pub fn bar_button_uv_for(action: DesktopBarAction, monitor_count: usize) -> Vec2 {
    px_rect_center_uv(bar_button_px_rect_for(action, monitor_count).expect("button rect"))
}

pub fn monitor_switch_button_uv() -> Vec2 {
    bar_button_uv_for(DesktopBarAction::MonitorSwitch, 2)
}

pub fn fps_chip_uv(idx: usize) -> Vec2 {
    px_rect_center_uv(fps_chip_px_rect(idx).expect("fps chip rect"))
}

pub fn two_monitor_layout() -> MonitorLayout {
    let m0 = MonitorRect {
        left: 0,
        top: 0,
        width: 1920,
        height: 1080,
        is_primary: true,
    };
    let m1 = MonitorRect {
        left: 1920,
        top: 0,
        width: 2560,
        height: 1440,
        is_primary: false,
    };
    MonitorLayout::from_monitors(&[m0, m1])
}

pub fn aim_at_bar_uv(state: &AppState, wid: WindowId, uv: Vec2) -> ControllerSample {
    let win = state.window(wid).expect("window exists");
    let w = DESKTOP_BAR_WIDTH_METERS;
    let h = w / DESKTOP_BAR_ASPECT_RATIO;
    let local = Vec3::new((uv.x - 0.5) * w, (0.5 - uv.y) * h, 1.0);
    ControllerSample {
        valid: true,
        pose: Affine3A::from_mat3_translation(
            win.bar_pose.matrix3.into(),
            win.bar_pose.transform_point3(local),
        ),
        ..Default::default()
    }
}

pub fn bar_sample(state: &AppState, wid: WindowId, uv: Vec2, trigger: f32) -> ControllerSample {
    let mut c = aim_at_bar_uv(state, wid, uv);
    c.trigger_value = trigger;
    c
}

pub fn desktop_sample(state: &AppState, uv: Vec2, trigger: f32, grab: bool) -> ControllerSample {
    let mut c = ray_aimed_at_desktop(state, uv);
    c.trigger_value = trigger;
    c.grab_pressed = grab;
    c
}

pub fn target_transform(cmds: &[AppCommand], target: OverlayId) -> Option<Affine3A> {
    cmds.iter().find_map(|c| match c {
        AppCommand::SetOverlayTransform {
            target: t,
            transform,
        } if *t == target => Some(*transform),
        _ => None,
    })
}

pub fn assert_affine_close(a: Affine3A, b: Affine3A, eps: f32) {
    assert!((a.matrix3.x_axis - b.matrix3.x_axis).length() <= eps);
    assert!((a.matrix3.y_axis - b.matrix3.y_axis).length() <= eps);
    assert!((a.matrix3.z_axis - b.matrix3.z_axis).length() <= eps);
    assert!((a.translation - b.translation).length() <= eps);
}

pub fn setup_no_wrist(monitors: MonitorLayout) -> (AppConfig, AppState, CommandBuffer) {
    let mut cfg = AppConfig::default();
    cfg.wrist.enabled = false;
    cfg.input.pointer_smoothing = 0.0;
    let mut state = AppState::new(cfg, monitors);
    let mut cmds = new_command_buffer();
    ensure_window_zero(&mut state, &mut cmds);
    state.tick(&frame(0, ControllerSample::default()), &cfg, &mut cmds);
    (cfg, state, cmds)
}

pub fn click_bar(
    state: &mut AppState,
    cfg: &AppConfig,
    wid: WindowId,
    uv: Vec2,
    t: &mut u64,
    cmds: &mut CommandBuffer,
) -> Vec<AppCommand> {
    let mut recorded = Vec::new();
    let mut c = aim_at_bar_uv(state, wid, uv);
    for trig in [0.0_f32, 0.9, 0.0] {
        c.trigger_value = trig;
        *t += 11;
        state.tick(&frame(*t, c), cfg, cmds);
        recorded.extend_from_slice(cmds);
    }
    recorded
}

pub fn toggle_keyboard_missing(
    state: &mut AppState,
    cfg: &AppConfig,
    now: u64,
    cmds: &mut CommandBuffer,
) {
    let mut c = ray_missing_all();
    c.toggle_keyboard = true;
    state.tick(&frame(now, c), cfg, cmds);
}

pub fn is_bar_interacting(state: &AppState) -> bool {
    matches!(state.mode, InteractionMode::BarInteracting { .. })
}

pub fn is_grabbing_desktop(state: &AppState, wid: WindowId) -> bool {
    matches!(state.mode, InteractionMode::Grabbing { target: OverlayId::Desktop(id), .. } if id == wid)
}

pub fn is_hovering_desktop(state: &AppState, wid: WindowId) -> bool {
    matches!(state.mode, InteractionMode::Hovering { target: OverlayId::Desktop(id), .. } if id == wid)
}

pub fn assert_locked_passthrough(cmds: &[AppCommand]) {
    assert!(!cmds.iter().any(|c| matches!(
        c,
        AppCommand::MoveMouseAbs { .. }
            | AppCommand::MouseButton { .. }
            | AppCommand::KeyScanCode { .. }
            | AppCommand::SetHighPriorityActionSet { active: true }
    )));
    assert!(
        !cmds
            .iter()
            .any(|c| matches!(c, AppCommand::UpdateLaser { visual: v, .. } if v.visible))
    );
}

pub fn track_laser(cmds: &[AppCommand], visible: &mut bool) {
    for c in cmds {
        if let AppCommand::UpdateLaser { visual: v, .. } = c {
            *visible = v.visible;
        }
    }
}

pub fn step_locked_idle(
    state: &mut AppState,
    cfg: &AppConfig,
    now: u64,
    right: ControllerSample,
    cmds: &mut CommandBuffer,
    laser_visible: &mut bool,
) {
    state.tick(&frame(now, right), cfg, cmds);
    track_laser(cmds, laser_visible);
    assert_eq!(state.mode, InteractionMode::Idle);
    assert!(!state.is_high_priority_active());
    assert!(!*laser_visible);
    assert_locked_passthrough(cmds);
}
