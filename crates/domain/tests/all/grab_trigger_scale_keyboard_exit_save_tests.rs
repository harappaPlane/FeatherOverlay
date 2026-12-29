use crate::grab_scale_keyboard_support::KeyboardScaleRig;
use crate::grab_scale_test_support::{approx, save_count};
use domain::{AppCommand, InteractionMode, KeyboardSize, OverlayId};

fn clean_rig() -> KeyboardScaleRig {
    let mut rig = KeyboardScaleRig::setup(KeyboardSize::Compact, |_| {});
    // A zero-displacement active tick keeps the scale clean.
    rig.push(0.0);
    assert!(matches!(
        rig.state.mode,
        InteractionMode::Grabbing {
            target: OverlayId::Keyboard,
            scale: Some(scale),
            ..
        } if !scale.dirty
    ));
    assert_eq!(save_count(&rig.cmds), 0);
    rig
}

fn dirty_rig() -> KeyboardScaleRig {
    let mut rig = clean_rig();
    let before = rig.state.config.keyboard.width_meters;
    rig.push(0.1);
    assert!(rig.state.config.keyboard.width_meters > before);
    assert!(approx(
        rig.state.config.keyboard.width_meters,
        before * (rig.cfg.input.grab_scale_speed * 0.1).exp(),
        1e-4
    ));
    assert!(matches!(
        rig.state.mode,
        InteractionMode::Grabbing {
            target: OverlayId::Keyboard,
            scale: Some(scale),
            ..
        } if scale.dirty
    ));
    assert_eq!(save_count(&rig.cmds), 0);
    rig
}

#[test]
fn deleting_last_window_while_scaling_keyboard_saves_and_hides() {
    let mut rig = dirty_rig();
    rig.cmds.clear();
    rig.state.delete_window(0, &mut rig.cmds);
    assert_eq!(save_count(&rig.cmds), 1);
    assert_eq!(rig.state.mode, InteractionMode::Hidden);
    assert_eq!(rig.state.window_count(), 0);
    assert!(!rig.state.desktop_visible);
    assert!(!rig.state.keyboard_visible);
}

#[test]
fn toggle_keyboard_while_scaling_keyboard_saves_once_and_idles() {
    let mut rig = dirty_rig();
    rig.right.toggle_keyboard = true;
    rig.cmds.clear();
    rig.tick();
    assert_eq!(save_count(&rig.cmds), 1);
    assert!(!rig.state.keyboard_visible);
    assert_eq!(rig.state.mode, InteractionMode::Idle);
    assert!(
        !rig.cmds
            .iter()
            .any(|c| matches!(c, AppCommand::MoveMouseAbs { .. }))
    );
    assert!(
        !rig.cmds
            .iter()
            .any(|c| matches!(c, AppCommand::UpdateLaser { visual: l, .. } if l.visible))
    );

    rig.right.toggle_keyboard = false;
    rig.tick();
    assert_eq!(save_count(&rig.cmds), 0);
    assert!(!rig.state.keyboard_visible);
}

#[test]
fn clean_keyboard_scale_without_push_never_saves_on_delete_or_toggle() {
    let mut deleted = clean_rig();
    deleted.cmds.clear();
    deleted.state.delete_window(0, &mut deleted.cmds);
    assert_eq!(save_count(&deleted.cmds), 0);
    assert_eq!(deleted.state.mode, InteractionMode::Hidden);

    let mut toggled = clean_rig();
    toggled.right.toggle_keyboard = true;
    toggled.cmds.clear();
    toggled.tick();
    assert_eq!(save_count(&toggled.cmds), 0);
    assert!(!toggled.state.keyboard_visible);
    assert_eq!(toggled.state.mode, InteractionMode::Idle);

    let mut hidden = clean_rig();
    hidden.right.toggle_overlay = true;
    hidden.cmds.clear();
    hidden.tick();
    assert_eq!(save_count(&hidden.cmds), 0);
    assert!(!hidden.state.is_desktop_visible());
    assert!(!hidden.state.keyboard_visible);
    assert_eq!(hidden.state.mode, InteractionMode::Hidden);
}

#[test]
fn hiding_desktop_while_scaling_keyboard_saves_exactly_once() {
    let mut rig = dirty_rig();
    rig.right.toggle_overlay = true;
    rig.cmds.clear();
    rig.tick();
    assert_eq!(save_count(&rig.cmds), 1);
    assert!(!rig.state.is_desktop_visible());
    assert!(!rig.state.keyboard_visible);
    assert_eq!(rig.state.mode, InteractionMode::Hidden);

    rig.right.toggle_overlay = false;
    rig.tick();
    assert_eq!(save_count(&rig.cmds), 0);
    assert_eq!(rig.state.mode, InteractionMode::Hidden);
}
