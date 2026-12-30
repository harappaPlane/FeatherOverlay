use crate::common::frame;
use crate::common::hand_switch_support::{grabbing, no_wrist_cfg, setup, step_r};
use crate::common::ray_aimed_at_desktop as aim;
use domain::Hand::Right;
use domain::InteractionMode::{ClickingOrDragging, Grabbing};
use domain::OverlayId::Desktop;
use domain::{AppCommand, AppState, ControllerSample};
use glam::Vec2;

fn mouse_pressed(cmds: &[AppCommand]) -> bool {
    cmds.iter()
        .any(|c| matches!(c, AppCommand::MouseButton { pressed: true, .. }))
}

fn assert_no_click_grab_or_steal(s: &AppState, cmds: &[AppCommand]) {
    assert_eq!(s.active_hand, Right);
    assert!(!mouse_pressed(cmds));
    assert!(!matches!(s.mode, ClickingOrDragging { .. }));
    assert!(!matches!(s.mode, Grabbing { .. }));
}

#[test]
fn tracking_loss_rearms_trigger_until_release() {
    let cfg = no_wrist_cfg();
    let (mut s, mut cmds) = setup(&cfg);
    let mut on = aim(&s, Vec2::new(0.5, 0.5));
    on.trigger_value = 0.9;
    step_r(&mut s, &cfg, &mut cmds, 10, on);
    assert!(mouse_pressed(&cmds) && matches!(s.mode, ClickingOrDragging { .. }));

    let lost = ControllerSample { valid: false, ..on };
    step_r(&mut s, &cfg, &mut cmds, 21, lost);
    assert!(!mouse_pressed(&cmds) && !matches!(s.mode, ClickingOrDragging { .. }));
    for i in 0..4_u64 {
        step_r(&mut s, &cfg, &mut cmds, 32 + i * 11, on);
        assert!(!mouse_pressed(&cmds) && !matches!(s.mode, ClickingOrDragging { .. }));
    }
    let mut rel = on;
    rel.trigger_value = 0.0;
    step_r(&mut s, &cfg, &mut cmds, 76, rel);
    step_r(&mut s, &cfg, &mut cmds, 87, on);
    assert!(mouse_pressed(&cmds) && matches!(s.mode, ClickingOrDragging { .. }));

    // Releasing on the first recovered tick must clear the rearm latch.
    let (mut s, mut cmds) = setup(&cfg);
    let mut on = aim(&s, Vec2::new(0.5, 0.5));
    on.trigger_value = 0.9;
    step_r(&mut s, &cfg, &mut cmds, 10, on);
    let lost = ControllerSample { valid: false, ..on };
    step_r(&mut s, &cfg, &mut cmds, 21, lost);
    let mut rel = on;
    rel.trigger_value = 0.0;
    step_r(&mut s, &cfg, &mut cmds, 32, rel);
    step_r(&mut s, &cfg, &mut cmds, 43, on);
    assert!(mouse_pressed(&cmds) && matches!(s.mode, ClickingOrDragging { .. }));
}

#[test]
fn tracking_loss_rearms_grab_until_release() {
    let cfg = no_wrist_cfg();
    let (mut s, mut cmds) = setup(&cfg);
    let mut g = aim(&s, Vec2::new(0.5, 0.5));
    g.grab_pressed = true;
    step_r(&mut s, &cfg, &mut cmds, 10, g);
    assert!(grabbing(&s, Right, Desktop(0)));

    let lost = ControllerSample { valid: false, ..g };
    step_r(&mut s, &cfg, &mut cmds, 21, lost);
    assert!(!matches!(s.mode, Grabbing { .. }));
    for i in 0..4_u64 {
        step_r(&mut s, &cfg, &mut cmds, 32 + i * 11, g);
        assert!(!matches!(s.mode, Grabbing { .. }));
    }
    let mut rel = g;
    rel.grab_pressed = false;
    step_r(&mut s, &cfg, &mut cmds, 76, rel);
    step_r(&mut s, &cfg, &mut cmds, 87, g);
    assert!(grabbing(&s, Right, Desktop(0)));

    // Releasing on the first recovered tick must clear the rearm latch.
    let (mut s, mut cmds) = setup(&cfg);
    let mut g = aim(&s, Vec2::new(0.5, 0.5));
    g.grab_pressed = true;
    step_r(&mut s, &cfg, &mut cmds, 10, g);
    let lost = ControllerSample { valid: false, ..g };
    step_r(&mut s, &cfg, &mut cmds, 21, lost);
    let mut rel = g;
    rel.grab_pressed = false;
    step_r(&mut s, &cfg, &mut cmds, 32, rel);
    step_r(&mut s, &cfg, &mut cmds, 43, g);
    assert!(grabbing(&s, Right, Desktop(0)));
}

#[test]
fn unsampled_stale_input_blocks_click_grab_and_hand_switch() {
    let cfg = no_wrist_cfg();
    let (mut s, mut cmds) = setup(&cfg);
    let mut stale_r = aim(&s, Vec2::new(0.5, 0.5));
    stale_r.actions_sampled = false;
    (stale_r.trigger_value, stale_r.grab_pressed) = (0.9, true);
    for i in 0..4_u64 {
        step_r(&mut s, &cfg, &mut cmds, 10 + i * 11, stale_r);
        assert_no_click_grab_or_steal(&s, &cmds);
    }

    let mut stale_l = aim(&s, Vec2::new(0.3, 0.5));
    stale_l.actions_sampled = false;
    (stale_l.trigger_value, stale_l.grab_pressed) = (0.9, true);
    for i in 0..4_u64 {
        let mut f = frame(60 + i * 11, ControllerSample::default());
        f.left = stale_l;
        s.tick(&f, &cfg, &mut cmds);
        assert_no_click_grab_or_steal(&s, &cmds);
    }
}
