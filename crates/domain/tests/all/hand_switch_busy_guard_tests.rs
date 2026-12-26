use crate::common;

use common::bar_sim::{bar_sample, click_bar, px_rect_center_uv, settings_button_uv};
use common::hand_switch_support::{
    bar_dragging, clicked, clicking, grabbing, keyed, no_wrist_cfg, setup, step, step_r,
    wrist_setup, wrist_state,
};
use common::{aim_at_wrist_button, ray_aimed_at_desktop as aim};
use domain::wrist::wrist_world_transform;
use domain::{
    ControllerSample, Hand, InteractionMode, OPACITY_SLIDER_HIT_PX, OverlayId, WristButtonAction,
    WristView,
};
use glam::Vec2;

#[test]
fn busy_active_hand_blocks_opposite_hand_switch() {
    let cfg = no_wrist_cfg();

    // Active hand clicking then dragging a desktop window.
    let (mut s, mut cmds) = setup(&cfg);
    let mut right = aim(&s, Vec2::new(0.5, 0.5));
    right.trigger_value = 0.9;
    step_r(&mut s, &cfg, &mut cmds, 10, right);
    assert!(clicking(&s, Hand::Right, false));
    let mut left = aim(&s, Vec2::new(0.3, 0.5));
    left.trigger_value = 0.9;
    step(&mut s, &cfg, &mut cmds, 21, left, right);
    assert_eq!(s.active_hand, Hand::Right);
    assert!(clicking(&s, Hand::Right, false));
    right = aim(&s, Vec2::new(0.65, 0.5));
    right.trigger_value = 0.9;
    left.grab_pressed = true;
    step(&mut s, &cfg, &mut cmds, 32, left, right);
    assert_eq!(s.active_hand, Hand::Right);
    assert!(clicking(&s, Hand::Right, true));

    // Active hand grabbing a desktop window.
    let (mut s, mut cmds) = setup(&cfg);
    let mut right = aim(&s, Vec2::new(0.5, 0.5));
    right.grab_pressed = true;
    step_r(&mut s, &cfg, &mut cmds, 10, right);
    assert!(grabbing(&s, Hand::Right, OverlayId::Desktop(0)));
    let mut left = aim(&s, Vec2::new(0.3, 0.5));
    left.trigger_value = 0.9;
    left.grab_pressed = true;
    step(&mut s, &cfg, &mut cmds, 21, left, right);
    assert_eq!(s.active_hand, Hand::Right);
    assert!(grabbing(&s, Hand::Right, OverlayId::Desktop(0)));

    // Active hand dragging the opacity slider on a desktop bar.
    let (mut s, mut cmds) = setup(&cfg);
    let mut t = 100_u64;
    click_bar(&mut s, &cfg, 0, settings_button_uv(), &mut t, &mut cmds);
    assert!(s.is_settings_open(0));
    let uv = px_rect_center_uv(OPACITY_SLIDER_HIT_PX);
    let right = bar_sample(&s, 0, uv, 0.9);
    t += 11;
    step_r(&mut s, &cfg, &mut cmds, t, right);
    assert!(bar_dragging(&s, Hand::Right));
    let mut left = aim(&s, Vec2::new(0.3, 0.5));
    left.trigger_value = 0.9;
    left.grab_pressed = true;
    t += 11;
    step(&mut s, &cfg, &mut cmds, t, left, right);
    assert_eq!(s.active_hand, Hand::Right);
    assert!(bar_dragging(&s, Hand::Right));

    // Active hand pressing a wrist button; left aims a desktop while anchored to the wrist.
    let (wcfg, mut s, mut cmds, holder) = wrist_setup();
    let world = wrist_world_transform(holder.pose, &wcfg.wrist);
    let mut right = aim_at_wrist_button(
        world,
        &wcfg,
        WristButtonAction::ToggleQuickSettings,
        WristView::Home,
    );
    right.trigger_value = 0.9;
    step(&mut s, &wcfg, &mut cmds, 111, holder, right);
    assert!(wrist_state(
        &s,
        Hand::Right,
        Some(WristButtonAction::ToggleQuickSettings)
    ));
    let mut left = aim(&s, Vec2::new(0.3, 0.5));
    left.raw_pose = Some(holder.pose);
    left.trigger_value = 0.9;
    left.grab_pressed = true;
    step(&mut s, &wcfg, &mut cmds, 122, left, right);
    assert_eq!(s.active_hand, Hand::Right);
    assert_eq!(
        s.wrist.pressed_btn,
        Some(WristButtonAction::ToggleQuickSettings)
    );
    assert!(wrist_state(
        &s,
        Hand::Right,
        Some(WristButtonAction::ToggleQuickSettings)
    ));
    assert!(!clicked(&cmds) && !keyed(&cmds));
}

#[test]
fn busy_bar_button_press_blocks_opposite_hand_switch() {
    let cfg = no_wrist_cfg();
    let (mut s, mut cmds) = setup(&cfg);
    let mut right = bar_sample(&s, 0, settings_button_uv(), 0.9);
    step_r(&mut s, &cfg, &mut cmds, 10, right);
    assert!(matches!(
        s.mode,
        InteractionMode::BarInteracting {
            hand: Hand::Right,
            pressed: Some(_),
            dragging_opacity: false,
            ..
        }
    ));
    let mut left = aim(&s, Vec2::new(0.3, 0.5));
    left.trigger_value = 0.9;
    left.grab_pressed = true;
    step(&mut s, &cfg, &mut cmds, 21, left, right);
    assert_eq!(s.active_hand, Hand::Right);
    assert!(matches!(
        s.mode,
        InteractionMode::BarInteracting {
            hand: Hand::Right,
            pressed: Some(_),
            ..
        }
    ));
    right.trigger_value = 0.0;
    step_r(&mut s, &cfg, &mut cmds, 32, right);
}

#[test]
fn unsampled_then_invalid_then_ready_still_suppresses_rising_edge() {
    let cfg = no_wrist_cfg();
    let (mut s, mut cmds) = setup(&cfg);
    let mut unsampled = aim(&s, Vec2::new(0.5, 0.5));
    unsampled.actions_sampled = false;
    step_r(&mut s, &cfg, &mut cmds, 10, unsampled);

    let invalid = ControllerSample {
        valid: false,
        actions_sampled: true,
        ..Default::default()
    };
    step_r(&mut s, &cfg, &mut cmds, 21, invalid);

    let mut held = aim(&s, Vec2::new(0.5, 0.5));
    held.trigger_value = 0.9;
    step_r(&mut s, &cfg, &mut cmds, 32, held);
    assert!(
        !clicked(&cmds),
        "must not fire rising edge after unsampled -> invalid -> held"
    );
}
