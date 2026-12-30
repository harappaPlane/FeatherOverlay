use crate::common;

use common::hand_switch_support::{
    clicked, clicking, grabbing, no_wrist_cfg, setup, step, step_r, unread, wrist_setup,
};
use common::{aim_at_wrist_uv, ray_aimed_at_desktop as aim};
use domain::wrist::wrist_world_transform;
use domain::{ControllerSample, Hand, InteractionMode, OverlayId};
use glam::Vec2;

#[test]
fn unsampled_boundary_suppresses_held_trigger_and_grab_entry() {
    assert!(ControllerSample::default().actions_sampled);
    let cfg = no_wrist_cfg();

    // Holding trigger while moving onto a desktop window must not click.
    let (mut s, mut cmds) = setup(&cfg);
    let mut on = aim(&s, Vec2::new(0.5, 0.5));
    on.trigger_value = 1.0;
    step_r(&mut s, &cfg, &mut cmds, 10, unread(on));
    step_r(&mut s, &cfg, &mut cmds, 21, on);
    assert!(matches!(s.mode, InteractionMode::Hovering { .. }) && !clicked(&cmds));
    step_r(&mut s, &cfg, &mut cmds, 32, on);
    assert!(!clicked(&cmds));
    let mut rel = on;
    rel.trigger_value = 0.0;
    step_r(&mut s, &cfg, &mut cmds, 43, rel);
    step_r(&mut s, &cfg, &mut cmds, 54, on);
    assert!(clicked(&cmds) && clicking(&s, Hand::Right, false));

    // Holding grab while moving onto a desktop window must not start a grab.
    let (mut s, mut cmds) = setup(&cfg);
    let mut grab = aim(&s, Vec2::new(0.5, 0.5));
    grab.grab_pressed = true;
    step_r(&mut s, &cfg, &mut cmds, 10, unread(grab));
    step_r(&mut s, &cfg, &mut cmds, 21, grab);
    assert!(!matches!(s.mode, InteractionMode::Grabbing { .. }));
    step_r(&mut s, &cfg, &mut cmds, 32, grab);
    assert!(!matches!(s.mode, InteractionMode::Grabbing { .. }));
    let mut rel = grab;
    rel.grab_pressed = false;
    step_r(&mut s, &cfg, &mut cmds, 43, rel);
    step_r(&mut s, &cfg, &mut cmds, 54, grab);
    assert!(grabbing(&s, Hand::Right, OverlayId::Desktop(0)));

    // Holding grab while moving onto the wrist watch must not start a wrist grab.
    let (cfg, mut s, mut cmds, left) = wrist_setup();
    let world = wrist_world_transform(left.pose, &cfg.wrist);
    let mut wgrab = aim_at_wrist_uv(world, &cfg, Vec2::new(0.5, 0.5));
    wgrab.grab_pressed = true;
    step(&mut s, &cfg, &mut cmds, 111, left, unread(wgrab));
    step(&mut s, &cfg, &mut cmds, 122, left, wgrab);
    assert!(!matches!(s.mode, InteractionMode::Grabbing { .. }));
    step(&mut s, &cfg, &mut cmds, 133, left, wgrab);
    assert!(!matches!(s.mode, InteractionMode::Grabbing { .. }));
    let mut rel = wgrab;
    rel.grab_pressed = false;
    step(&mut s, &cfg, &mut cmds, 144, left, rel);
    step(&mut s, &cfg, &mut cmds, 155, left, wgrab);
    assert!(grabbing(&s, Hand::Right, OverlayId::Wrist));
}

#[test]
fn tracking_drop_releases_click_and_held_trigger_waits_for_repull() {
    let cfg = no_wrist_cfg();
    let (mut s, mut cmds) = setup(&cfg);
    let mut on = aim(&s, Vec2::new(0.5, 0.5));
    on.trigger_value = 0.9;
    step_r(&mut s, &cfg, &mut cmds, 10, on);
    assert!(clicked(&cmds) && clicking(&s, Hand::Right, false));
    step_r(&mut s, &cfg, &mut cmds, 21, on);
    assert!(clicking(&s, Hand::Right, false));
    let lost = ControllerSample { valid: false, ..on };
    step_r(&mut s, &cfg, &mut cmds, 32, lost);
    assert!(cmds.contains(&domain::AppCommand::MouseButton {
        button: domain::MouseBtn::Left,
        pressed: false,
    }));
    assert!(!matches!(
        s.mode,
        InteractionMode::ClickingOrDragging { .. }
    ));
    let mut held = on;
    held.trigger_value = 1.0;
    for i in 0..6_u64 {
        step_r(&mut s, &cfg, &mut cmds, 43 + i * 11, held);
        assert!(!clicked(&cmds) && !matches!(s.mode, InteractionMode::ClickingOrDragging { .. }));
    }
    let mut rel = held;
    rel.trigger_value = 0.0;
    step_r(&mut s, &cfg, &mut cmds, 120, rel);
    step_r(&mut s, &cfg, &mut cmds, 131, held);
    assert!(clicked(&cmds) && clicking(&s, Hand::Right, false));
}
