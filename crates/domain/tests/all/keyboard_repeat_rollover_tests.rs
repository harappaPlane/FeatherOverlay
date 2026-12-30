use crate::keyboard_repeat_support::*;
use domain::{Hand, HapticKind};

#[test]
fn two_hand_rollover_repeats_only_latest_key_and_does_not_return_to_old_key() {
    let (cfg, mut state, mut cmds, _) = setup();
    let mut left_a = aim(&state, &cfg, "a", 0.9);
    let mut right_s = aim(&state, &cfg, "s", 0.0);

    // Left holds 'a' and it repeats after the default delay.
    cmds.clear();
    tick_hands(&mut state, &cfg, &mut cmds, 100, left_a, right_s);
    assert_eq!(key_count_sc(&cmds, SC_A, false, true), 1);
    assert_eq!(haptic_count(&cmds, Hand::Left, HapticKind::KeyPress), 1);

    cmds.clear();
    tick_hands(&mut state, &cfg, &mut cmds, 500, left_a, right_s);
    assert_eq!(key_count_sc(&cmds, SC_A, false, true), 1, "a repeats");
    assert_eq!(
        haptic_count(&cmds, Hand::Left, HapticKind::KeyRepeat),
        1,
        "a repeat haptic uses left hand"
    );

    // Right presses 's' while Left still holds 'a': latest key becomes 's'.
    right_s.trigger_value = 0.9;
    cmds.clear();
    tick_hands(&mut state, &cfg, &mut cmds, 520, left_a, right_s);
    assert_eq!(key_count_sc(&cmds, SC_S, false, true), 1, "s press");
    assert_eq!(key_count_sc(&cmds, SC_A, false, true), 0);
    assert_eq!(haptic_count(&cmds, Hand::Right, HapticKind::KeyPress), 1);

    // Old 'a' interval tick is suppressed; new 's' waits its own delay.
    cmds.clear();
    tick_hands(&mut state, &cfg, &mut cmds, 550, left_a, right_s);
    assert_eq!(any_key_press(&cmds), 0, "a must not repeat after rollover");
    assert_eq!(repeat_haptic_count(&cmds), 0);

    cmds.clear();
    tick_hands(&mut state, &cfg, &mut cmds, 920, left_a, right_s);
    assert_eq!(key_count_sc(&cmds, SC_S, false, true), 1, "s repeats");
    assert_eq!(key_count_sc(&cmds, SC_A, false, true), 0);
    assert_eq!(
        haptic_count(&cmds, Hand::Right, HapticKind::KeyRepeat),
        1,
        "s repeat haptic uses right hand"
    );
    assert_eq!(
        haptic_count(&cmds, Hand::Left, HapticKind::KeyRepeat),
        0,
        "a must not emit repeat haptic"
    );

    // Release 's' while 'a' is still held: no KEYUP for 'a', and no repeat resumes.
    right_s.trigger_value = 0.0;
    cmds.clear();
    tick_hands(&mut state, &cfg, &mut cmds, 960, left_a, right_s);
    assert_eq!(key_count_sc(&cmds, SC_S, false, false), 1, "s KEYUP");
    assert_eq!(
        key_count_sc(&cmds, SC_A, false, false),
        0,
        "a stays pressed"
    );
    assert_eq!(repeat_haptic_count(&cmds), 0);

    let mut checked_after_release = 0usize;
    for now in [1200u64, 1400, 1800, 2300] {
        cmds.clear();
        tick_hands(&mut state, &cfg, &mut cmds, now, left_a, right_s);
        assert_eq!(any_key_press(&cmds), 0, "a must not resume at {now}ms");
        assert_eq!(repeat_haptic_count(&cmds), 0, "no repeat haptic at {now}ms");
        assert_eq!(key_count_sc(&cmds, SC_A, false, false), 0);
        checked_after_release += 1;
    }
    assert_eq!(checked_after_release, 4);

    // Releasing still-held 'a' later emits one KEYUP and stops everything.
    left_a.trigger_value = 0.0;
    cmds.clear();
    tick_hands(&mut state, &cfg, &mut cmds, 2400, left_a, right_s);
    assert_eq!(key_count_sc(&cmds, SC_A, false, false), 1, "a final KEYUP");
    assert_eq!(repeat_haptic_count(&cmds), 0);
}

#[test]
fn both_hands_holding_same_key_is_safe_and_never_duplicates_events() {
    let (cfg, mut state, mut cmds, _) = setup();
    let mut left_a = aim(&state, &cfg, "a", 0.9);
    let mut right_a = aim(&state, &cfg, "a", 0.0);

    cmds.clear();
    tick_hands(&mut state, &cfg, &mut cmds, 100, left_a, right_a);
    assert_eq!(key_count_sc(&cmds, SC_A, false, true), 1, "left press");

    // Right presses the same key: deduplicated, no second KEYDOWN.
    right_a.trigger_value = 0.9;
    cmds.clear();
    tick_hands(&mut state, &cfg, &mut cmds, 120, left_a, right_a);
    assert_eq!(key_count_sc(&cmds, SC_A, false, true), 0, "dedup press");

    let mut repeat_ticks_fired = 0usize;
    let mut checked_ticks = 0usize;
    for now in [520u64, 600, 700, 800, 900] {
        cmds.clear();
        tick_hands(&mut state, &cfg, &mut cmds, now, left_a, right_a);
        let downs = key_count_sc(&cmds, SC_A, false, true);
        let haptics = repeat_haptic_count(&cmds);
        assert!(downs <= 1, "duplicate KEYDOWN at {now}ms: {downs}");
        assert!(haptics <= 1, "duplicate KeyRepeat haptic at {now}ms");
        assert_eq!(
            key_count_sc(&cmds, SC_A, false, false),
            0,
            "no KEYUP while both hands hold"
        );
        if downs == 1 {
            repeat_ticks_fired += 1;
        }
        checked_ticks += 1;
    }
    assert_eq!(checked_ticks, 5);
    assert!(
        repeat_ticks_fired > 0,
        "same-key hold must still repeat at most once per tick"
    );

    // Release right first: left still holds, so no KEYUP yet.
    right_a.trigger_value = 0.0;
    cmds.clear();
    tick_hands(&mut state, &cfg, &mut cmds, 1000, left_a, right_a);
    assert_eq!(key_count_sc(&cmds, SC_A, false, false), 0);
    cmds.clear();
    tick_hands(&mut state, &cfg, &mut cmds, 1200, left_a, right_a);
    assert_eq!(key_count_sc(&cmds, SC_A, false, false), 0);

    // Release left: exactly one KEYUP, then no more repeats.
    left_a.trigger_value = 0.0;
    cmds.clear();
    tick_hands(&mut state, &cfg, &mut cmds, 1300, left_a, right_a);
    assert_eq!(key_count_sc(&cmds, SC_A, false, false), 1, "final KEYUP");

    let mut checked_after_release = 0usize;
    for now in [1400u64, 1800, 2300] {
        cmds.clear();
        tick_hands(&mut state, &cfg, &mut cmds, now, left_a, right_a);
        assert_eq!(key_count_sc(&cmds, SC_A, false, true), 0);
        assert_eq!(repeat_haptic_count(&cmds), 0);
        checked_after_release += 1;
    }
    assert_eq!(checked_after_release, 3);
}
