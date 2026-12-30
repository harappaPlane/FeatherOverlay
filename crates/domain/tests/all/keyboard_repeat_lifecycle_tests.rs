use crate::keyboard_repeat_support::*;
use domain::{Hand, HapticKind};

#[test]
fn normal_key_hold_repeats_after_delay_each_interval_and_stops_on_release() {
    let (cfg, mut state, mut cmds, _) = setup();
    let key = key_by_label(&cfg, "a");
    let press_ms = 100;
    let mut sample = aim(&state, &cfg, key.label, 0.9);

    // Initial press: KEYDOWN plus KeyPress haptic only.
    cmds.clear();
    tick(&mut state, &cfg, &mut cmds, press_ms, sample);
    assert_eq!(key_count(&cmds, key, true), 1, "initial press KEYDOWN");
    assert_eq!(key_count(&cmds, key, false), 0, "press must not KEYUP");
    assert_eq!(
        haptic_count(&cmds, Hand::Right, HapticKind::KeyPress),
        1,
        "initial press must emit KeyPress haptic"
    );
    assert_eq!(repeat_haptic_count(&cmds), 0, "no KeyRepeat on press");

    // delay - 1: still no repeat or repeat haptic.
    cmds.clear();
    let before_delay = press_ms + DEFAULT_DELAY_MS - 1;
    tick(&mut state, &cfg, &mut cmds, before_delay, sample);
    assert_eq!(key_count(&cmds, key, true), 0, "delay-1 must not repeat");
    assert_eq!(
        repeat_haptic_count(&cmds),
        0,
        "delay-1 must not emit KeyRepeat haptic"
    );

    // Exact delay boundary: first repeat with no KEYUP.
    cmds.clear();
    let first_repeat = press_ms + DEFAULT_DELAY_MS;
    tick(&mut state, &cfg, &mut cmds, first_repeat, sample);
    assert_eq!(key_count(&cmds, key, true), 1, "delay boundary repeats");
    assert_eq!(key_count(&cmds, key, false), 0, "repeat must not KEYUP");
    assert_eq!(
        haptic_count(&cmds, Hand::Right, HapticKind::KeyRepeat),
        1,
        "first repeat must emit KeyRepeat haptic"
    );
    assert_eq!(any_key_press(&cmds), 1, "one KEYDOWN per repeat tick");

    // interval - 1 stays silent.
    cmds.clear();
    tick(
        &mut state,
        &cfg,
        &mut cmds,
        first_repeat + DEFAULT_INTERVAL_MS - 1,
        sample,
    );
    assert_eq!(any_key_press(&cmds), 0, "interval-1 must not repeat");
    assert_eq!(repeat_haptic_count(&cmds), 0);

    // Several consecutive intervals each fire exactly once.
    let mut fired_intervals = 0usize;
    for k in 1..=3u64 {
        cmds.clear();
        let now = first_repeat + DEFAULT_INTERVAL_MS * k;
        tick(&mut state, &cfg, &mut cmds, now, sample);
        assert_eq!(key_count(&cmds, key, true), 1, "interval {k}");
        assert_eq!(key_count(&cmds, key, false), 0, "interval {k} KEYUP");
        assert_eq!(
            haptic_count(&cmds, Hand::Right, HapticKind::KeyRepeat),
            1,
            "interval {k} KeyRepeat haptic"
        );
        fired_intervals += 1;
    }
    assert_eq!(fired_intervals, 3, "all interval ticks must execute");

    // Release: one KEYUP, no same-tick repeat, then silence.
    sample.trigger_value = 0.0;
    cmds.clear();
    let release_ms = first_repeat + DEFAULT_INTERVAL_MS * 3 + 7;
    tick(&mut state, &cfg, &mut cmds, release_ms, sample);
    assert_eq!(key_count(&cmds, key, false), 1, "release emits KEYUP");
    assert_eq!(
        key_count(&cmds, key, true),
        0,
        "release tick must not repeat"
    );
    assert_eq!(repeat_haptic_count(&cmds), 0, "release emits no KeyRepeat");

    let mut checked_after_release = 0usize;
    for offset in [200u64, 1000, 2500] {
        cmds.clear();
        tick(&mut state, &cfg, &mut cmds, first_repeat + offset, sample);
        assert_eq!(any_key_press(&cmds), 0, "repeat after release");
        assert_eq!(key_count(&cmds, key, false), 0, "duplicate KEYUP");
        assert_eq!(repeat_haptic_count(&cmds), 0);
        checked_after_release += 1;
    }
    assert_eq!(checked_after_release, 3);
}

#[test]
fn large_time_jump_emits_one_repeat_and_reanchors_next_repeat() {
    let (cfg, mut state, mut cmds, _) = setup();
    let key = key_by_label(&cfg, "a");
    let sample = aim(&state, &cfg, key.label, 0.9);

    cmds.clear();
    tick(&mut state, &cfg, &mut cmds, 100, sample);
    assert_eq!(key_count(&cmds, key, true), 1, "initial press");

    // Jump 5000ms in a single tick: exactly one repeat, never a burst.
    cmds.clear();
    let jump_ms = 5100;
    tick(&mut state, &cfg, &mut cmds, jump_ms, sample);
    assert_eq!(key_count(&cmds, key, true), 1, "single KEYDOWN on jump");
    assert_eq!(key_count(&cmds, key, false), 0, "jump must not KEYUP");
    assert_eq!(any_key_press(&cmds), 1, "one KEYDOWN per tick maximum");
    assert_eq!(
        haptic_count(&cmds, Hand::Right, HapticKind::KeyRepeat),
        1,
        "jump emits one KeyRepeat haptic"
    );

    // Next repeat is re-anchored to the jump tick + interval.
    cmds.clear();
    tick(
        &mut state,
        &cfg,
        &mut cmds,
        jump_ms + DEFAULT_INTERVAL_MS - 1,
        sample,
    );
    assert_eq!(key_count(&cmds, key, true), 0, "re-anchored interval-1");
    assert_eq!(repeat_haptic_count(&cmds), 0);

    cmds.clear();
    tick(
        &mut state,
        &cfg,
        &mut cmds,
        jump_ms + DEFAULT_INTERVAL_MS,
        sample,
    );
    assert_eq!(key_count(&cmds, key, true), 1, "re-anchored interval due");
    assert_eq!(
        haptic_count(&cmds, Hand::Right, HapticKind::KeyRepeat),
        1,
        "re-anchored repeat haptic"
    );
}
