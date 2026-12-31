use crate::common;

use common::bar_sim::{aim_at_bar_uv, delete_button_uv, lock_button_uv};
use common::{
    aim_at_wrist_button, ray_aimed_at_desktop, single_monitor, wrist_cfg_zero_offset, wrist_frame,
    wrist_left_facing_hmd,
};
use domain::wrist::wrist_world_transform;
use domain::{
    AppCommand, AppConfig, AppState, ControllerSample, WristButtonAction, new_command_buffer,
};
use glam::Vec2;

fn no_wrist_cfg() -> AppConfig {
    let mut cfg = AppConfig::default();
    cfg.input.pointer_smoothing = 0.0;
    cfg.wrist.enabled = false;
    cfg
}

fn step(
    s: &mut AppState,
    cfg: &AppConfig,
    cmds: &mut domain::CommandBuffer,
    t: &mut u64,
    left: ControllerSample,
    right: ControllerSample,
) {
    *t += 11;
    s.tick(&wrist_frame(*t, left, right), cfg, cmds);
}

fn track_lasers(cmds: &[AppCommand], vis: &mut [bool; 2]) {
    for c in cmds {
        if let AppCommand::UpdateLaser { hand, visual } = c {
            vis[*hand as usize] = visual.visible;
        }
    }
}

#[test]
fn stale_hits_do_not_emit_ghost_laser_on_delete_lock_or_wrist_flip() {
    // 1. Last window deleted while Left aims at Desktop(0).
    let cfg = no_wrist_cfg();
    let mut s = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
    common::ensure_window_zero(&mut s, &mut cmds);
    let (mut t, mut vis) = (0_u64, [false, false]);
    let left_dt = ray_aimed_at_desktop(&s, Vec2::new(0.4, 0.5));
    let mut right_del = aim_at_bar_uv(&s, 0, delete_button_uv());
    right_del.trigger_value = 0.9;
    step(&mut s, &cfg, &mut cmds, &mut t, left_dt, right_del);
    track_lasers(&cmds, &mut vis);
    assert_eq!(vis, [true, true]);

    right_del.trigger_value = 0.0;
    step(&mut s, &cfg, &mut cmds, &mut t, left_dt, right_del);
    track_lasers(&cmds, &mut vis);
    assert_eq!(s.window_count(), 0);
    assert_eq!(vis, [false, false], "ghost laser after last window delete");
    assert_eq!(s.high_priority_hands(), [false, false]);

    // 2. Window locked while Left aims at Desktop(0).
    let mut s = AppState::new(cfg, single_monitor());
    common::ensure_window_zero(&mut s, &mut cmds);
    (t, vis) = (0, [false, false]);
    let left_dt = ray_aimed_at_desktop(&s, Vec2::new(0.4, 0.5));
    let mut right_lock = aim_at_bar_uv(&s, 0, lock_button_uv());
    right_lock.trigger_value = 0.9;
    step(&mut s, &cfg, &mut cmds, &mut t, left_dt, right_lock);
    track_lasers(&cmds, &mut vis);
    assert!(vis[0]);
    right_lock.trigger_value = 0.0;
    step(&mut s, &cfg, &mut cmds, &mut t, left_dt, right_lock);
    track_lasers(&cmds, &mut vis);
    assert!(s.is_window_locked(0));
    assert!(!vis[0], "ghost laser on locked window");
    assert!(!s.high_priority_hands()[0]);

    // 3. Disabling the wrist hides the laser immediately without ghosting.
    let wcfg = wrist_cfg_zero_offset();
    let mut s = AppState::new(wcfg, single_monitor());
    s.desktop_visible = false;
    (t, vis) = (0, [false, false]);
    let holder = wrist_left_facing_hmd();
    let world = wrist_world_transform(holder.pose, &wcfg.wrist);
    let mut right_btn = aim_at_wrist_button(world, &wcfg, WristButtonAction::ToggleSettings);
    right_btn.trigger_value = 0.9;
    step(&mut s, &wcfg, &mut cmds, &mut t, holder, right_btn);
    right_btn.trigger_value = 0.0;
    step(&mut s, &wcfg, &mut cmds, &mut t, holder, right_btn);
    assert!(s.settings.visible);
    let mut close_btn = right_btn;
    close_btn.trigger_value = 0.9;
    step(&mut s, &wcfg, &mut cmds, &mut t, holder, close_btn);
    close_btn.trigger_value = 0.0;
    step(&mut s, &wcfg, &mut cmds, &mut t, holder, close_btn);
    assert!(!s.settings.visible);
    step(&mut s, &wcfg, &mut cmds, &mut t, holder, close_btn);
    track_lasers(&cmds, &mut vis);
    assert!(vis[1], "wrist laser should be visible before disabling");
    let mut disabled = wcfg;
    disabled.wrist.enabled = false;
    step(&mut s, &disabled, &mut cmds, &mut t, holder, close_btn);
    track_lasers(&cmds, &mut vis);
    assert!(!vis[1], "ghost laser after wrist disabled");
    assert!(!s.high_priority_hands()[1]);
}
