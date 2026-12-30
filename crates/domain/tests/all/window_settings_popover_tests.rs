use crate::common;

use common::bar_sim::{
    bar_button_uv_for, bar_sample, click_bar, fps_chip_uv, monitor_switch_button_uv,
};
use common::{
    dual_monitors, frame, ray_missing_all, tap_wrist_button, wrist_cfg_zero_offset, wrist_frame,
    wrist_left_facing_hmd,
};
use domain::{
    AppCommand, AppState, DESKTOP_BAR_TEX_HEIGHT, DESKTOP_BAR_TEX_WIDTH, DesktopBarAction,
    DesktopBarPopover, OPACITY_SLIDER_HIT_PX, OverlayId, WristButtonAction,
    desktop_bar_relative_pose, new_command_buffer,
};
use glam::{Affine3A, Vec2, Vec3};

#[test]
fn settings_popover_exclusivity_monitor_fps_and_opacity_slider_drag_save() {
    let cfg = wrist_cfg_zero_offset();
    let mut state = AppState::new(cfg, dual_monitors());
    let mut cmds = new_command_buffer();
    let left = wrist_left_facing_hmd();
    let mut t = 100_u64;
    state.tick(&wrist_frame(t, left, ray_missing_all()), &cfg, &mut cmds);
    for _ in 0..2 {
        tap_wrist_button(
            &mut state,
            &cfg,
            left,
            WristButtonAction::AddWindow,
            &mut t,
            &mut cmds,
        );
    }
    for (wid, x) in [(0_u8, -1.2_f32), (1_u8, 1.2_f32)] {
        let win = state.window_mut(wid).unwrap();
        win.pose = Affine3A::from_translation(Vec3::new(x, 0.0, -1.5));
        win.bar_pose = desktop_bar_relative_pose(win.pose, win.size.1);
    }

    tap_wrist_button(
        &mut state,
        &cfg,
        left,
        WristButtonAction::ToggleKeyboard,
        &mut t,
        &mut cmds,
    );
    assert!(state.keyboard_visible);
    let settings_uv = bar_button_uv_for(DesktopBarAction::ToggleSettings, 2);
    click_bar(&mut state, &cfg, 0, settings_uv, &mut t, &mut cmds);
    assert_eq!(state.popover, DesktopBarPopover::WindowSettings(0));
    assert!(!state.keyboard_visible);

    click_bar(&mut state, &cfg, 1, settings_uv, &mut t, &mut cmds);
    assert_eq!(state.popover, DesktopBarPopover::WindowSettings(1));

    let mon_cmds = click_bar(
        &mut state,
        &cfg,
        1,
        monitor_switch_button_uv(),
        &mut t,
        &mut cmds,
    );
    assert!(
        mon_cmds
            .iter()
            .any(|c| matches!(c, AppCommand::AttachWindowMonitor { window_id: 1, .. }))
    );
    let fps_cmds = click_bar(&mut state, &cfg, 1, fps_chip_uv(2), &mut t, &mut cmds);
    assert!(fps_cmds.contains(&AppCommand::SetWindowFps {
        window_id: 1,
        fps: 90
    }));
    assert_eq!(state.window(1).unwrap().fps, 90);

    let (sx, sy, sw, sh) = OPACITY_SLIDER_HIT_PX;
    let sv = (sy as f32 + sh as f32 * 0.5) / DESKTOP_BAR_TEX_HEIGHT as f32;
    let left_u = (sx as f32 + 1.0) / DESKTOP_BAR_TEX_WIDTH as f32;
    let mid_u = (sx as f32 + sw as f32 * 0.5) / DESKTOP_BAR_TEX_WIDTH as f32;

    t += 11;
    state.tick(
        &frame(t, bar_sample(&state, 1, Vec2::new(left_u, sv), 0.9)),
        &cfg,
        &mut cmds,
    );
    assert!(cmds.iter().any(|c| matches!(
        c,
        AppCommand::SetOverlayAlpha { target: OverlayId::Desktop(1), alpha }
            if *alpha >= 0.099 && *alpha <= 0.15
    )));
    assert!(!cmds.contains(&AppCommand::SaveConfigAsync));

    t += 11;
    state.tick(
        &frame(t, bar_sample(&state, 1, Vec2::new(mid_u, sv), 0.9)),
        &cfg,
        &mut cmds,
    );
    assert!(cmds.iter().any(|c| matches!(
        c,
        AppCommand::SetOverlayAlpha { target: OverlayId::Desktop(1), alpha }
            if *alpha >= 0.45 && *alpha <= 0.65
    )));
    assert!(!cmds.contains(&AppCommand::SaveConfigAsync));

    t += 11;
    state.tick(
        &frame(t, bar_sample(&state, 1, Vec2::new(mid_u, sv), 0.0)),
        &cfg,
        &mut cmds,
    );
    assert!(cmds.contains(&AppCommand::SaveConfigAsync));
    let saved = state.effective_config().display.opacity;
    assert!((saved - state.window(1).unwrap().opacity).abs() < 1e-4);
}
