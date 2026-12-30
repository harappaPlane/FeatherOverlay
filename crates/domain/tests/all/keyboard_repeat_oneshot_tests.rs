use crate::keyboard_repeat_support::*;
use domain::state::keyboard::StickyState;
use domain::{Hand, HapticKind};

#[test]
fn oneshot_shift_releases_together_with_long_pressed_key() {
    let (cfg, mut state, mut cmds, _) = setup();
    let mut shift = aim(&state, &cfg, "Shift", 0.9);
    let mut a = aim(&state, &cfg, "a", 0.9);

    // Tap Shift into OneShot state; its KEYUP must be deferred.
    cmds.clear();
    tick(&mut state, &cfg, &mut cmds, 30, shift);
    assert_eq!(
        key_count_sc(&cmds, SC_SHIFT, false, true),
        1,
        "Shift OneShot KEYDOWN"
    );
    shift.trigger_value = 0.0;
    cmds.clear();
    tick(&mut state, &cfg, &mut cmds, 40, shift);
    assert_eq!(
        key_count_sc(&cmds, SC_SHIFT, false, false),
        0,
        "OneShot Shift must stay down after tap"
    );
    assert_eq!(state.keyboard.shift.state, StickyState::OneShot);

    // Hold 'a' with OneShot Shift active.
    cmds.clear();
    tick(&mut state, &cfg, &mut cmds, 100, a);
    assert_eq!(key_count_sc(&cmds, SC_A, false, true), 1, "a KEYDOWN");
    assert_eq!(
        haptic_count(&cmds, Hand::Right, HapticKind::KeyPress),
        1,
        "a KeyPress haptic"
    );
    assert_eq!(
        key_count_sc(&cmds, SC_SHIFT, false, false),
        0,
        "Shift KEYUP must not fire on a press"
    );

    // Repeat 'a' at delay and interval boundaries: Shift stays down.
    let mut repeat_ticks = 0usize;
    for now in [500u64, 550, 600] {
        cmds.clear();
        tick(&mut state, &cfg, &mut cmds, now, a);
        assert_eq!(
            key_count_sc(&cmds, SC_A, false, true),
            1,
            "a repeat at {now}"
        );
        assert_eq!(
            haptic_count(&cmds, Hand::Right, HapticKind::KeyRepeat),
            1,
            "a KeyRepeat haptic at {now}"
        );
        assert_eq!(
            key_count_sc(&cmds, SC_SHIFT, false, false),
            0,
            "Shift must remain down during repeat at {now}"
        );
        repeat_ticks += 1;
    }
    assert_eq!(repeat_ticks, 3);

    // Releasing 'a' emits both 'a' KEYUP and deferred Shift KEYUP.
    a.trigger_value = 0.0;
    cmds.clear();
    tick(&mut state, &cfg, &mut cmds, 650, a);
    assert_eq!(key_count_sc(&cmds, SC_A, false, false), 1, "a KEYUP");
    assert_eq!(
        key_count_sc(&cmds, SC_SHIFT, false, false),
        1,
        "Shift KEYUP"
    );
    assert_eq!(
        key_count_sc(&cmds, SC_A, false, true),
        0,
        "no repeat on release"
    );
    assert_eq!(repeat_haptic_count(&cmds), 0);

    // After release there are no further repeats or duplicate KEYUPs.
    let mut checked_after_release = 0usize;
    for now in [750u64, 1100, 1500] {
        cmds.clear();
        tick(&mut state, &cfg, &mut cmds, now, a);
        assert_eq!(any_key_press(&cmds), 0, "repeat after release at {now}");
        assert_eq!(key_count_sc(&cmds, SC_SHIFT, false, false), 0);
        assert_eq!(repeat_haptic_count(&cmds), 0);
        checked_after_release += 1;
    }
    assert_eq!(checked_after_release, 3);
}
