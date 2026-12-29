use crate::common::wrist_frame;
use crate::grab_scale_keyboard_support::KeyboardScaleRig;
use crate::grab_scale_test_support::{STEP_MS, approx, save_count, tick_right, width_count};
use crate::grab_scale_wrist_support::WristScaleRig;
use domain::{InteractionMode, KeyboardSize, OverlayId};

fn dirty_keyboard_rig() -> KeyboardScaleRig {
    let mut rig = KeyboardScaleRig::setup(KeyboardSize::Compact, |_| {});
    rig.push(0.1);
    assert!(rig.state.config.keyboard.width_meters > 0.8);
    rig
}

#[test]
fn unrelated_config_reload_keeps_active_keyboard_and_wrist_scale() {
    let mut kb = KeyboardScaleRig::setup(KeyboardSize::Compact, |_| {});
    kb.push(0.1);
    let kb_scaled = kb.state.config.keyboard.width_meters;
    let mut next_cfg = kb.cfg;
    assert!(approx(next_cfg.keyboard.width_meters, 0.8, 1e-6));
    next_cfg.ui.language = next_cfg.ui.language.toggle();
    tick_right(&mut kb.state, &next_cfg, &mut kb.cmds, &mut kb.t, kb.right);
    assert!(approx(
        kb.state.config.keyboard.width_meters,
        kb_scaled,
        1e-5
    ));
    assert_eq!(width_count(&kb.cmds, OverlayId::Keyboard), 0);
    assert_eq!(kb.state.config.ui.language, next_cfg.ui.language);

    let mut wr = WristScaleRig::setup(false);
    wr.push_local(0.1);
    let wr_scaled = wr.state.config.wrist.width_meters;
    let mut next_cfg = wr.cfg;
    assert!(approx(next_cfg.wrist.width_meters, 0.12, 1e-6));
    next_cfg.ui.language = next_cfg.ui.language.toggle();
    wr.t += STEP_MS;
    let input = wrist_frame(wr.t, wr.left, wr.right);
    wr.state.tick(&input, &next_cfg, &mut wr.cmds);
    assert!(approx(wr.state.config.wrist.width_meters, wr_scaled, 1e-5));
    assert_eq!(width_count(&wr.cmds, OverlayId::Wrist), 0);
    assert_eq!(wr.state.config.ui.language, next_cfg.ui.language);
}

#[test]
fn abnormal_keyboard_scale_exit_saves_exactly_once() {
    let mut unsampled = dirty_keyboard_rig();
    let scaled = unsampled.state.config.keyboard.width_meters;
    unsampled.right.actions_sampled = false;
    unsampled.tick();
    assert_eq!(save_count(&unsampled.cmds), 1);
    assert_eq!(unsampled.state.mode, InteractionMode::Idle);
    assert!(approx(
        unsampled.state.config.keyboard.width_meters,
        scaled,
        1e-6
    ));
    unsampled.right.actions_sampled = true;
    unsampled.right.grab_pressed = false;
    unsampled.right.trigger_value = 0.0;
    unsampled.tick();
    assert_eq!(save_count(&unsampled.cmds), 0);

    let mut nan = dirty_keyboard_rig();
    let scaled = nan.state.config.keyboard.width_meters;
    nan.right.trigger_value = f32::NAN;
    nan.tick();
    assert_eq!(save_count(&nan.cmds), 1);
    assert!(matches!(
        nan.state.mode,
        InteractionMode::Grabbing {
            target: OverlayId::Keyboard,
            scale: None,
            ..
        }
    ));
    assert!(approx(nan.state.config.keyboard.width_meters, scaled, 1e-6));
    nan.right.trigger_value = 0.0;
    nan.tick();
    assert_eq!(save_count(&nan.cmds), 0);
    assert!(matches!(
        nan.state.mode,
        InteractionMode::Grabbing {
            target: OverlayId::Keyboard,
            scale: None,
            ..
        }
    ));
}
