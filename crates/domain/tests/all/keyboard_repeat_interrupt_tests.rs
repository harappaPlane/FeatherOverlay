use crate::common::{ray_aimed_at_desktop, ray_missing_all};
use crate::keyboard_repeat_support::*;
use domain::{Hand, HapticKind, InteractionMode};
use glam::Vec2;

#[test]
fn moving_laser_to_other_key_or_off_keyboard_releases_and_stops_repeat() {
    // Slide from held 'a' onto another key 's' while trigger stays pulled.
    let (cfg, mut state, mut cmds, _) = setup();
    let on_a = aim(&state, &cfg, "a", 0.9);
    cmds.clear();
    tick(&mut state, &cfg, &mut cmds, 100, on_a);
    assert_eq!(key_count_sc(&cmds, SC_A, false, true), 1);
    cmds.clear();
    tick(&mut state, &cfg, &mut cmds, 500, on_a);
    assert_eq!(
        key_count_sc(&cmds, SC_A, false, true),
        1,
        "repeat before move"
    );
    assert_eq!(
        haptic_count(&cmds, Hand::Right, HapticKind::KeyRepeat),
        1,
        "KeyRepeat active before move"
    );

    let on_s = aim(&state, &cfg, "s", 0.9);
    cmds.clear();
    tick(&mut state, &cfg, &mut cmds, 520, on_s);
    assert_eq!(
        key_count_sc(&cmds, SC_A, false, false),
        1,
        "a KEYUP on slide"
    );
    assert_eq!(
        key_count_sc(&cmds, SC_S, false, true),
        0,
        "slide must not press s"
    );
    assert_eq!(any_key_press(&cmds), 0);
    assert_eq!(repeat_haptic_count(&cmds), 0);

    let mut checked_after_slide = 0usize;
    for now in [600u64, 1000, 1400] {
        cmds.clear();
        tick(&mut state, &cfg, &mut cmds, now, on_s);
        assert_eq!(any_key_press(&cmds), 0, "slide repeat at {now}ms");
        assert_eq!(repeat_haptic_count(&cmds), 0);
        checked_after_slide += 1;
    }
    assert_eq!(checked_after_slide, 3);

    // Slide from held 'a' to empty space outside the keyboard.
    let (cfg, mut state, mut cmds, _) = setup();
    let on_a = aim(&state, &cfg, "a", 0.9);
    cmds.clear();
    tick(&mut state, &cfg, &mut cmds, 100, on_a);
    assert_eq!(key_count_sc(&cmds, SC_A, false, true), 1);
    cmds.clear();
    tick(&mut state, &cfg, &mut cmds, 500, on_a);
    assert_eq!(
        key_count_sc(&cmds, SC_A, false, true),
        1,
        "repeat before leave"
    );
    assert_eq!(haptic_count(&cmds, Hand::Right, HapticKind::KeyRepeat), 1);

    let mut away = ray_missing_all();
    away.trigger_value = 0.9;
    cmds.clear();
    tick(&mut state, &cfg, &mut cmds, 520, away);
    assert_eq!(
        key_count_sc(&cmds, SC_A, false, false),
        1,
        "a KEYUP off keyboard"
    );
    assert_eq!(any_key_press(&cmds), 0);
    assert_eq!(repeat_haptic_count(&cmds), 0);

    let mut checked_off_keyboard = 0usize;
    for now in [600u64, 1000, 1400] {
        cmds.clear();
        tick(&mut state, &cfg, &mut cmds, now, away);
        assert_eq!(any_key_press(&cmds), 0, "off-keyboard repeat at {now}ms");
        assert_eq!(repeat_haptic_count(&cmds), 0);
        checked_off_keyboard += 1;
    }
    assert_eq!(checked_off_keyboard, 3);
}

#[test]
fn keyboard_hide_and_grab_start_release_held_key_and_stop_repeat() {
    // Hiding the keyboard while holding 'a'.
    let (cfg, mut state, mut cmds, _) = setup();
    let on_a = aim(&state, &cfg, "a", 0.9);
    cmds.clear();
    tick(&mut state, &cfg, &mut cmds, 100, on_a);
    assert_eq!(key_count_sc(&cmds, SC_A, false, true), 1);
    cmds.clear();
    tick(&mut state, &cfg, &mut cmds, 500, on_a);
    assert_eq!(
        key_count_sc(&cmds, SC_A, false, true),
        1,
        "repeat before hide"
    );
    assert_eq!(haptic_count(&cmds, Hand::Right, HapticKind::KeyRepeat), 1);

    let mut hide = on_a;
    hide.toggle_keyboard = true;
    cmds.clear();
    tick(&mut state, &cfg, &mut cmds, 520, hide);
    assert!(!state.keyboard_visible, "toggle must hide keyboard");
    assert_eq!(
        key_count_sc(&cmds, SC_A, false, false),
        1,
        "hide releases a"
    );
    assert_eq!(any_key_press(&cmds), 0);
    assert_eq!(repeat_haptic_count(&cmds), 0);

    hide.toggle_keyboard = false;
    let mut checked_hidden = 0usize;
    for now in [600u64, 1000, 1600] {
        cmds.clear();
        tick(&mut state, &cfg, &mut cmds, now, hide);
        assert!(!state.keyboard_visible);
        assert_eq!(any_key_press(&cmds), 0, "hidden repeat at {now}ms");
        assert_eq!(repeat_haptic_count(&cmds), 0);
        checked_hidden += 1;
    }
    assert_eq!(checked_hidden, 3);

    // Starting a grab with the other hand while 'a' is held.
    let (cfg, mut state, mut cmds, _) = setup();
    let left_a = aim(&state, &cfg, "a", 0.9);
    let right_idle = ray_missing_all();
    cmds.clear();
    tick_hands(&mut state, &cfg, &mut cmds, 100, left_a, right_idle);
    assert_eq!(key_count_sc(&cmds, SC_A, false, true), 1);
    cmds.clear();
    tick_hands(&mut state, &cfg, &mut cmds, 500, left_a, right_idle);
    assert_eq!(
        key_count_sc(&cmds, SC_A, false, true),
        1,
        "repeat before grab"
    );
    assert_eq!(haptic_count(&cmds, Hand::Left, HapticKind::KeyRepeat), 1);

    let mut grab = ray_aimed_at_desktop(&state, Vec2::new(0.5, 0.5));
    grab.grab_pressed = true;
    cmds.clear();
    tick_hands(&mut state, &cfg, &mut cmds, 520, left_a, grab);
    assert!(matches!(
        state.mode,
        InteractionMode::Grabbing {
            hand: Hand::Right,
            ..
        }
    ));
    assert_eq!(
        key_count_sc(&cmds, SC_A, false, false),
        1,
        "grab releases a"
    );
    assert_eq!(any_key_press(&cmds), 0);
    assert_eq!(repeat_haptic_count(&cmds), 0);

    let mut checked_grabbing = 0usize;
    for now in [600u64, 1000, 1600] {
        cmds.clear();
        tick_hands(&mut state, &cfg, &mut cmds, now, left_a, grab);
        assert_eq!(any_key_press(&cmds), 0, "grab repeat at {now}ms");
        assert_eq!(repeat_haptic_count(&cmds), 0);
        checked_grabbing += 1;
    }
    assert_eq!(checked_grabbing, 3);
}
