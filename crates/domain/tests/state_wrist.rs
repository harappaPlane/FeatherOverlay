mod common;

use common::{aim_at_wrist_button, single_monitor};
use domain::wrist::wrist_world_transform;
use domain::{
    AppCommand, AppConfig, AppState, ControllerSample, DeviceBattery, FrameInput, Hand,
    InteractionMode, KeyboardLayoutKind, OverlayId, WristButtonAction, new_command_buffer,
};
use glam::{Affine3A, Vec3};

fn tap_wrist(
    state: &mut AppState,
    cfg: &AppConfig,
    left: ControllerSample,
    action: WristButtonAction,
    t: &mut u64,
    cmds: &mut domain::CommandBuffer,
) {
    let wrist_world = wrist_world_transform(left.pose, &cfg.wrist);
    let mut right = aim_at_wrist_button(wrist_world, cfg, action, state.wrist.quick_settings_open);
    for trig in [0.9, 0.0] {
        right.trigger_value = trig;
        *t += 20;
        let input = FrameInput {
            now_ms: *t,
            dt_secs: 0.011,
            left,
            right,
            ..Default::default()
        };
        state.tick(&input, cfg, cmds);
    }
}

#[test]
fn wrist_priority_raycast_os_isolation_and_diff_redraws() {
    let mut cfg = AppConfig::default();
    cfg.input.pointer_smoothing = 0.0;
    cfg.wrist.offset_x = 0.0;
    cfg.wrist.offset_y = 0.0;
    cfg.wrist.offset_z = 0.0;
    cfg.wrist.rotation_x_deg = 0.0;
    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
    let left = ControllerSample {
        valid: true,
        pose: Affine3A::from_translation(Vec3::new(0.0, 0.0, -0.4)),
        ..Default::default()
    };
    let wrist_world = wrist_world_transform(left.pose, &cfg.wrist);
    let right = aim_at_wrist_button(
        wrist_world,
        &cfg,
        WristButtonAction::ToggleQuickSettings,
        false,
    );
    // Wrist raycast beats Desktop behind it and isolates OS mouse commands
    state.tick(
        &FrameInput {
            now_ms: 100,
            dt_secs: 0.011,
            left,
            right,
            ..Default::default()
        },
        &cfg,
        &mut cmds,
    );
    assert!(state.wrist.visible);
    assert!(matches!(
        state.mode,
        InteractionMode::WristInteracting {
            hand: Hand::Right,
            ..
        }
    ));
    assert!(!cmds.iter().any(|c| matches!(
        c,
        AppCommand::MoveMouseAbs { .. } | AppCommand::MouseButton { .. }
    )));
    assert!(cmds.contains(&AppCommand::RedrawWristUi));
    // Stationary tick -> no RedrawWristUi
    state.tick(
        &FrameInput {
            now_ms: 200,
            dt_secs: 0.011,
            left,
            right,
            ..Default::default()
        },
        &cfg,
        &mut cmds,
    );
    assert!(!cmds.contains(&AppCommand::RedrawWristUi));
    // Crossing 1s boundary -> RedrawWristUi
    state.tick(
        &FrameInput {
            now_ms: 1000,
            dt_secs: 0.011,
            left,
            right,
            ..Default::default()
        },
        &cfg,
        &mut cmds,
    );
    assert!(cmds.contains(&AppCommand::RedrawWristUi));
    // Battery change -> RedrawWristUi
    let mut batteries = [DeviceBattery::default(); 8];
    batteries[0] = DeviceBattery {
        present: true,
        level: 0.75,
        is_charging: false,
    };
    state.tick(
        &FrameInput {
            now_ms: 1020,
            dt_secs: 0.011,
            left,
            right,
            batteries,
            ..Default::default()
        },
        &cfg,
        &mut cmds,
    );
    assert!(cmds.contains(&AppCommand::RedrawWristUi));
    // Open quick settings and mutate FPS, diagonal, opacity, layout
    let mut t = 1040_u64;
    tap_wrist(
        &mut state,
        &cfg,
        left,
        WristButtonAction::ToggleQuickSettings,
        &mut t,
        &mut cmds,
    );
    assert!(state.wrist.quick_settings_open);
    tap_wrist(
        &mut state,
        &cfg,
        left,
        WristButtonAction::CycleCaptureFps,
        &mut t,
        &mut cmds,
    );
    assert_eq!(state.effective_config().performance.capture_fps, 60);
    assert!(cmds.contains(&AppCommand::SaveConfigAsync));
    tap_wrist(
        &mut state,
        &cfg,
        left,
        WristButtonAction::AdjustDiagonal(1),
        &mut t,
        &mut cmds,
    );
    assert!(cmds.iter().any(|x| matches!(
        x,
        AppCommand::SetOverlayWidth {
            target: OverlayId::Desktop,
            ..
        }
    )));
    tap_wrist(
        &mut state,
        &cfg,
        left,
        WristButtonAction::AdjustOpacity(-1),
        &mut t,
        &mut cmds,
    );
    assert!(cmds.iter().any(|x| matches!(
        x,
        AppCommand::SetOverlayAlpha {
            target: OverlayId::Desktop,
            ..
        }
    )));
    tap_wrist(
        &mut state,
        &cfg,
        left,
        WristButtonAction::ToggleKeyboardLayout,
        &mut t,
        &mut cmds,
    );
    assert_eq!(
        state.effective_config().keyboard.layout,
        KeyboardLayoutKind::Us
    );
    assert!(cmds.contains(&AppCommand::SetKeyboardLayout(KeyboardLayoutKind::Us)));
}
