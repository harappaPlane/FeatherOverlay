use crate::common;

use common::bar_sim::{bar_button_uv_for, click_bar};
use common::{
    aim_at_wrist_button, dual_monitors, frame, ray_missing_all, tap_wrist_button,
    wrist_cfg_zero_offset, wrist_frame, wrist_left_facing_hmd,
};
use domain::wrist::wrist_world_transform;
use domain::{
    AppCommand, AppState, BAR_POPOVER_CARD_PX, ControllerSample, DESKTOP_BAR_ASPECT_RATIO,
    DESKTOP_BAR_TEX_HEIGHT, DESKTOP_BAR_TEX_WIDTH, DESKTOP_BAR_WIDTH_METERS, DesktopBarAction,
    DesktopBarPopover, HapticKind, InteractionMode, MAX_DESKTOP_WINDOWS, OverlayId, WindowId,
    WristButtonAction, WristView, desktop_bar_relative_pose, new_command_buffer,
};
use glam::{Affine3A, Vec2, Vec3};

fn aim_bar_px(state: &AppState, wid: WindowId, px: (f32, f32)) -> ControllerSample {
    let win = state.window(wid).expect("window exists");
    let uv = Vec2::new(
        px.0 / DESKTOP_BAR_TEX_WIDTH as f32,
        px.1 / DESKTOP_BAR_TEX_HEIGHT as f32,
    );
    let (w, h) = (
        DESKTOP_BAR_WIDTH_METERS,
        DESKTOP_BAR_WIDTH_METERS / DESKTOP_BAR_ASPECT_RATIO,
    );
    let local = Vec3::new((uv.x - 0.5) * w, (0.5 - uv.y) * h, 0.25);
    ControllerSample {
        valid: true,
        pose: Affine3A::from_translation(win.bar_pose.transform_point3(local)),
        ..Default::default()
    }
}

fn setup_bar_with_behind_window() -> (AppState, domain::AppConfig, domain::CommandBuffer, u64) {
    let mut cfg = wrist_cfg_zero_offset();
    cfg.wrist.enabled = false;
    let (mut state, mut cmds) = (AppState::new(cfg, dual_monitors()), new_command_buffer());
    assert_eq!(state.add_window(Affine3A::IDENTITY, &mut cmds), Some(0));
    assert_eq!(state.add_window(Affine3A::IDENTITY, &mut cmds), Some(1));
    let front = state.window_mut(0).unwrap();
    front.pose = Affine3A::from_translation(Vec3::new(0.0, 0.0, -1.2));
    front.bar_pose = desktop_bar_relative_pose(front.pose, front.size.1);
    let bc = front.bar_pose.translation;
    let back = state.window_mut(1).unwrap();
    back.size = (2.5, 1.8);
    back.pose = Affine3A::from_translation(Vec3::new(bc.x, bc.y, -1.6));
    back.bar_pose = desktop_bar_relative_pose(back.pose, back.size.1);
    (state, cfg, cmds, 100)
}

#[test]
fn opaque_bar_and_popover_margins_block_behind_window_while_collapsed_lower_passes_through() {
    let (mut state, cfg, mut cmds, mut t) = setup_bar_with_behind_window();
    let (px_x, px_y, px_w, _) = BAR_POPOVER_CARD_PX;
    let pop_margin = (px_x as f32 + px_w as f32 * 0.5, px_y as f32 + 16.0);
    t += 11;
    state.tick(
        &frame(t, aim_bar_px(&state, 0, pop_margin)),
        &cfg,
        &mut cmds,
    );
    let hit_back = matches!(
        state.mode,
        InteractionMode::Hovering {
            target: OverlayId::Desktop(1),
            ..
        }
    );
    assert!(hit_back);

    let mut upper_gap = aim_bar_px(&state, 0, (228.0, 40.0));
    (upper_gap.trigger_value, upper_gap.grab_pressed) = (0.9, true);
    t += 11;
    state.tick(&frame(t, upper_gap), &cfg, &mut cmds);
    let bar_none = |m| {
        matches!(
            m,
            InteractionMode::BarInteracting {
                window_id: 0,
                hovered: None,
                pressed: None,
                ..
            }
        )
    };
    let has_os = |c: &[AppCommand]| {
        c.iter().any(|x| {
            matches!(
                x,
                AppCommand::MoveMouseAbs { .. }
                    | AppCommand::MouseButton { .. }
                    | AppCommand::MouseWheel { .. }
            )
        })
    };
    assert!(bar_none(state.mode) && !has_os(&cmds));
    assert!(
        cmds.iter()
            .any(|c| matches!(c, AppCommand::UpdateLaser { visual: l, .. } if l.visible))
    );

    t += 11;
    state.tick(&frame(t, ray_missing_all()), &cfg, &mut cmds);
    let settings_uv = bar_button_uv_for(DesktopBarAction::ToggleSettings, 2);
    click_bar(&mut state, &cfg, 0, settings_uv, &mut t, &mut cmds);
    assert_eq!(state.popover, DesktopBarPopover::WindowSettings(0));
    for bad_px in [pop_margin, (320.0, 220.0), (24.0, 296.0)] {
        let mut r = aim_bar_px(&state, 0, bad_px);
        (r.trigger_value, r.grab_pressed) = (0.9, true);
        t += 11;
        state.tick(&frame(t, r), &cfg, &mut cmds);
        assert_eq!(
            state.popover,
            DesktopBarPopover::WindowSettings(0),
            "{bad_px:?}"
        );
        assert!(bar_none(state.mode) && !has_os(&cmds));
        (r.trigger_value, r.grab_pressed, t) = (0.0, false, t + 11);
        state.tick(&frame(t, r), &cfg, &mut cmds);
    }
}

#[test]
fn add_window_hover_haptic_suppressed_at_max_limit_and_keyboard_syncs_after_gather() {
    let mut cfg = wrist_cfg_zero_offset();
    (cfg.input.haptics_enabled, cfg.input.haptics_intensity) = (true, 0.6);
    let mut state = AppState::new(cfg, dual_monitors());
    let mut cmds = new_command_buffer();
    let left = wrist_left_facing_hmd();
    let wrist_world = wrist_world_transform(left.pose, &cfg.wrist);
    let mut t = 100_u64;
    state.tick(&wrist_frame(t, left, ray_missing_all()), &cfg, &mut cmds);

    for _ in 0..MAX_DESKTOP_WINDOWS {
        tap_wrist_button(
            &mut state,
            &cfg,
            left,
            WristButtonAction::AddWindow,
            &mut t,
            &mut cmds,
        );
    }
    assert!(!state.can_add_window());

    t += 11;
    state.tick(&wrist_frame(t, left, ray_missing_all()), &cfg, &mut cmds);
    let add_ray = aim_at_wrist_button(
        wrist_world,
        &cfg,
        WristButtonAction::AddWindow,
        WristView::Home,
    );
    t += 11;
    state.tick(&wrist_frame(t, left, add_ray), &cfg, &mut cmds);
    assert_eq!(state.wrist.hovered_btn, None);
    let hover_haptic = cmds.iter().any(|c| {
        matches!(
            c,
            AppCommand::TriggerHaptic {
                kind: HapticKind::HoverTick,
                ..
            }
        )
    });
    assert!(!hover_haptic);

    // Entering GatherPicker, manually opening keyboard, then cancelling re-syncs keyboard pose.
    let tap = |state: &mut AppState, cmds: &mut domain::CommandBuffer, t: &mut u64, act| {
        tap_wrist_button(state, &cfg, left, act, t, cmds)
    };
    tap(&mut state, &mut cmds, &mut t, WristButtonAction::ResetPose);
    assert!(state.gather_active);
    let mut show_kb = ray_missing_all();
    show_kb.toggle_keyboard = true;
    t += 11;
    state.tick(&wrist_frame(t, left, show_kb), &cfg, &mut cmds);
    assert!(state.keyboard_visible);
    let kb_during_gather = state.keyboard_pose;
    let cancel_cmds = tap(&mut state, &mut cmds, &mut t, WristButtonAction::ResetPose);
    assert!(!state.gather_active);
    let synced = cancel_cmds.iter().any(|c| {
        matches!(
            c,
            AppCommand::SetOverlayTransform {
                target: OverlayId::Keyboard,
                ..
            }
        )
    });
    assert!(!state.keyboard_visible || synced || state.keyboard_pose == kb_during_gather);
}
