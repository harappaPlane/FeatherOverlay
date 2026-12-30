use crate::common;

use common::bar_sim::{aim_at_bar_uv, lock_button_uv};
use common::hand_switch_support::{
    assert_holds, clicked, grabbing, no_wrist_cfg, setup, step, step_r, wrist_setup,
};
use common::{
    aim_at_keyboard_key, aim_at_wrist_button, aim_at_wrist_uv, ray_aimed_at_desktop as aim,
    ray_missing_all as miss,
};
use domain::wrist::wrist_world_transform;
use domain::{Hand, InteractionMode, KeyboardLayoutKind, OverlayId, WristButtonAction, WristView};
use glam::Vec2;

#[test]
fn opposite_hand_hover_never_switches_active_hand() {
    let cfg = no_wrist_cfg();
    let (mut s, mut cmds) = setup(&cfg);
    let left = aim(&s, Vec2::new(0.35, 0.5));
    let mut lost = miss();
    lost.valid = false;
    // Active hand misses / loses tracking while opposite hand hovers a desktop window.
    assert_holds(&mut s, &cfg, &mut cmds, 100, left, lost, 30);
    assert_holds(&mut s, &cfg, &mut cmds, 500, left, miss(), 300);
    assert_eq!(s.active_hand, Hand::Right);
    // Hover-only on bar, keyboard, and wrist watch never switches either.
    let bar = aim_at_bar_uv(&s, 0, lock_button_uv());
    assert_holds(&mut s, &cfg, &mut cmds, 4000, bar, miss(), 300);
    let mut show = miss();
    show.toggle_keyboard = true;
    step_r(&mut s, &cfg, &mut cmds, 7500, show);
    assert!(s.keyboard_visible);
    let kb = aim_at_keyboard_key(&s, KeyboardLayoutKind::Jis, "a");
    assert_holds(&mut s, &cfg, &mut cmds, 7600, kb, miss(), 300);
    let (wcfg, mut s, mut cmds, holder) = wrist_setup();
    s.active_hand = Hand::Left;
    let world = wrist_world_transform(holder.pose, &wcfg.wrist);
    let hover = aim_at_wrist_button(
        world,
        &wcfg,
        WristButtonAction::ToggleQuickSettings,
        WristView::Home,
    );
    for i in 0..300_u64 {
        step(&mut s, &wcfg, &mut cmds, 1000 + i * 11, holder, hover);
        assert_eq!(s.active_hand, Hand::Left);
        assert!(!matches!(s.mode, InteractionMode::WristInteracting { .. }));
    }
    assert_eq!(s.wrist.hovered_btn, None);
}

#[test]
fn empty_space_and_held_entry_do_not_switch_active_hand() {
    let cfg = no_wrist_cfg();
    let (mut s, mut cmds) = setup(&cfg);
    let mut left = miss();
    left.trigger_value = 0.9;
    step(&mut s, &cfg, &mut cmds, 10, left, miss());
    assert_eq!(s.active_hand, Hand::Right);
    left.trigger_value = 0.0;
    left.grab_pressed = true;
    step(&mut s, &cfg, &mut cmds, 21, left, miss());
    assert_eq!(s.active_hand, Hand::Right);
    // Grab held in empty space then entering a desktop window must not switch or grab.
    let mut held_grab = aim(&s, Vec2::new(0.35, 0.5));
    held_grab.grab_pressed = true;
    step(&mut s, &cfg, &mut cmds, 32, held_grab, miss());
    assert_eq!(s.active_hand, Hand::Right);
    assert!(!matches!(s.mode, InteractionMode::Grabbing { .. }));
    // Trigger held in empty space then entering a desktop window must not switch or click.
    step(&mut s, &cfg, &mut cmds, 43, miss(), miss());
    let mut held_trig = miss();
    held_trig.trigger_value = 0.9;
    step(&mut s, &cfg, &mut cmds, 54, held_trig, miss());
    assert_eq!(s.active_hand, Hand::Right);
    let mut on = aim(&s, Vec2::new(0.35, 0.5));
    on.trigger_value = 0.9;
    step(&mut s, &cfg, &mut cmds, 65, on, miss());
    assert_eq!(s.active_hand, Hand::Right);
    assert!(!clicked(&cmds));
}

#[test]
fn opposite_hand_grab_rising_switches_and_starts_grab() {
    let cfg = no_wrist_cfg();
    let (mut s, mut cmds) = setup(&cfg);
    let mut left = aim(&s, Vec2::new(0.35, 0.5));
    left.grab_pressed = true;
    step(&mut s, &cfg, &mut cmds, 10, left, miss());
    assert_eq!(s.active_hand, Hand::Left);
    assert!(grabbing(&s, Hand::Left, OverlayId::Desktop(0)));

    let (mut s, mut cmds) = setup(&cfg);
    let mut show = miss();
    show.toggle_keyboard = true;
    step_r(&mut s, &cfg, &mut cmds, 10, show);
    let mut left = aim_at_keyboard_key(&s, KeyboardLayoutKind::Jis, "a");
    left.grab_pressed = true;
    step(&mut s, &cfg, &mut cmds, 21, left, miss());
    assert_eq!(s.active_hand, Hand::Left);
    assert!(grabbing(&s, Hand::Left, OverlayId::Keyboard));

    let (wcfg, mut s, mut cmds, holder) = wrist_setup();
    s.active_hand = Hand::Left;
    let world = wrist_world_transform(holder.pose, &wcfg.wrist);
    let mut right = aim_at_wrist_uv(world, &wcfg, Vec2::new(0.5, 0.5));
    right.grab_pressed = true;
    step(&mut s, &wcfg, &mut cmds, 111, holder, right);
    assert_eq!(s.active_hand, Hand::Right);
    assert!(grabbing(&s, Hand::Right, OverlayId::Wrist));
}
