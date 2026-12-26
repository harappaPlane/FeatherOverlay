use crate::common;

use common::bar_sim::{aim_at_bar_uv, lock_button_uv};
use common::hand_switch_support::{
    bar_state, clicked, clicking, hovering, keyed, no_wrist_cfg, setup, step, step_r, wrist_setup,
    wrist_state,
};
use common::{
    aim_at_keyboard_key, aim_at_wrist_button, ray_aimed_at_desktop as aim, ray_missing_all as miss,
};
use domain::wrist::wrist_world_transform;
use domain::{DesktopBarAction, Hand, KeyboardLayoutKind, OverlayId, WristButtonAction, WristView};
use glam::Vec2;

#[test]
fn opposite_hand_press_switches_without_action_and_repull_acts() {
    let cfg = no_wrist_cfg();

    // Desktop window: first press switches and hovers only; re-pull clicks.
    let (mut s, mut cmds) = setup(&cfg);
    let mut left = aim(&s, Vec2::new(0.35, 0.5));
    left.trigger_value = 0.9;
    step(&mut s, &cfg, &mut cmds, 100, left, miss());
    assert_eq!(s.active_hand, Hand::Left);
    assert!(hovering(&s, Hand::Left, OverlayId::Desktop(0)));
    assert!(!clicked(&cmds));
    step(&mut s, &cfg, &mut cmds, 111, left, miss());
    assert!(!clicked(&cmds));
    left.trigger_value = 0.0;
    step(&mut s, &cfg, &mut cmds, 122, left, miss());
    left.trigger_value = 0.9;
    step(&mut s, &cfg, &mut cmds, 133, left, miss());
    assert!(clicked(&cmds) && clicking(&s, Hand::Left, false));

    // Desktop bar: first press switches and shows hover only; re-pull locks on release.
    let (mut s, mut cmds) = setup(&cfg);
    let mut left = aim_at_bar_uv(&s, 0, lock_button_uv());
    left.trigger_value = 0.9;
    step(&mut s, &cfg, &mut cmds, 100, left, miss());
    assert_eq!(s.active_hand, Hand::Left);
    assert!(bar_state(
        &s,
        Hand::Left,
        Some(DesktopBarAction::ToggleLock),
        None,
        false
    ));
    assert!(!s.is_window_locked(0));
    step(&mut s, &cfg, &mut cmds, 111, left, miss());
    assert!(bar_state(
        &s,
        Hand::Left,
        Some(DesktopBarAction::ToggleLock),
        None,
        false
    ));
    left.trigger_value = 0.0;
    step(&mut s, &cfg, &mut cmds, 122, left, miss());
    left.trigger_value = 0.9;
    step(&mut s, &cfg, &mut cmds, 133, left, miss());
    assert!(bar_state(
        &s,
        Hand::Left,
        Some(DesktopBarAction::ToggleLock),
        Some(DesktopBarAction::ToggleLock),
        false
    ));
    assert!(!s.is_window_locked(0));
    left.trigger_value = 0.0;
    step(&mut s, &cfg, &mut cmds, 144, left, miss());
    assert!(s.is_window_locked(0));

    // Keyboard: first press switches and hovers only; re-pull presses the key.
    let (mut s, mut cmds) = setup(&cfg);
    let mut show = miss();
    show.toggle_keyboard = true;
    step_r(&mut s, &cfg, &mut cmds, 100, show);
    assert!(s.keyboard_visible);
    let mut left = aim_at_keyboard_key(&s, KeyboardLayoutKind::Jis, "a");
    left.trigger_value = 0.9;
    step(&mut s, &cfg, &mut cmds, 111, left, miss());
    assert_eq!(s.active_hand, Hand::Left);
    assert!(hovering(&s, Hand::Left, OverlayId::Keyboard));
    assert!(!keyed(&cmds));
    step(&mut s, &cfg, &mut cmds, 122, left, miss());
    assert!(!keyed(&cmds));
    left.trigger_value = 0.0;
    step(&mut s, &cfg, &mut cmds, 133, left, miss());
    left.trigger_value = 0.9;
    step(&mut s, &cfg, &mut cmds, 144, left, miss());
    assert!(keyed(&cmds) && clicking(&s, Hand::Left, false));

    // Wrist watch: right is wrist_hand.other(); first press switches without pressing.
    let (wcfg, mut s, mut cmds, holder) = wrist_setup();
    s.active_hand = Hand::Left;
    let world = wrist_world_transform(holder.pose, &wcfg.wrist);
    let mut right = aim_at_wrist_button(
        world,
        &wcfg,
        WristButtonAction::ToggleQuickSettings,
        WristView::Home,
    );
    right.trigger_value = 0.9;
    step(&mut s, &wcfg, &mut cmds, 111, holder, right);
    assert_eq!(s.active_hand, Hand::Right);
    assert_eq!(s.wrist.pressed_btn, None);
    assert_eq!(s.wrist.view, WristView::Home);
    assert!(wrist_state(&s, Hand::Right, None));
    step(&mut s, &wcfg, &mut cmds, 122, holder, right);
    assert_eq!(s.wrist.pressed_btn, None);
    right.trigger_value = 0.0;
    step(&mut s, &wcfg, &mut cmds, 133, holder, right);
    assert_eq!(s.wrist.pressed_btn, None);
    right.trigger_value = 0.9;
    step(&mut s, &wcfg, &mut cmds, 144, holder, right);
    assert_eq!(
        s.wrist.pressed_btn,
        Some(WristButtonAction::ToggleQuickSettings)
    );
    assert_eq!(s.wrist.view, WristView::Home);
    right.trigger_value = 0.0;
    step(&mut s, &wcfg, &mut cmds, 155, holder, right);
    assert_eq!(s.wrist.view, WristView::QuickSettings);
}
