use crate::keyboard_repeat_support::*;
use domain::{Hand, HapticKind};

#[test]
fn repeat_enabled_false_suppresses_repeat_but_still_types_and_releases() {
    let mut cfg = base_cfg();
    cfg.keyboard.repeat_enabled = false;
    let (cfg, mut state, mut cmds, _) = setup_with(cfg);
    let key = key_by_label(&cfg, "a");
    let mut sample = aim(&state, &cfg, key.label, 0.9);

    cmds.clear();
    tick(&mut state, &cfg, &mut cmds, 100, sample);
    assert_eq!(key_count(&cmds, key, true), 1, "initial KEYDOWN");
    assert_eq!(
        haptic_count(&cmds, Hand::Right, HapticKind::KeyPress),
        1,
        "initial KeyPress haptic still fires"
    );

    let mut checked = 0usize;
    for now in [500u64, 550, 600, 1000, 2000] {
        cmds.clear();
        tick(&mut state, &cfg, &mut cmds, now, sample);
        assert_eq!(key_count(&cmds, key, true), 0, "disabled repeat at {now}ms");
        assert_eq!(key_count(&cmds, key, false), 0);
        assert_eq!(repeat_haptic_count(&cmds), 0);
        checked += 1;
    }
    assert_eq!(checked, 5);

    sample.trigger_value = 0.0;
    cmds.clear();
    tick(&mut state, &cfg, &mut cmds, 2100, sample);
    assert_eq!(key_count(&cmds, key, false), 1, "release KEYUP once");
    assert_eq!(repeat_haptic_count(&cmds), 0);
}

#[test]
fn hot_reloading_repeat_enabled_false_stops_active_repeat() {
    let (cfg, mut state, mut cmds, _) = setup();
    let key = key_by_label(&cfg, "a");
    let mut sample = aim(&state, &cfg, key.label, 0.9);

    cmds.clear();
    tick(&mut state, &cfg, &mut cmds, 100, sample);
    assert_eq!(key_count(&cmds, key, true), 1);

    cmds.clear();
    tick(&mut state, &cfg, &mut cmds, 500, sample);
    assert_eq!(
        key_count(&cmds, key, true),
        1,
        "repeat active before reload"
    );
    assert_eq!(
        haptic_count(&cmds, Hand::Right, HapticKind::KeyRepeat),
        1,
        "KeyRepeat active before reload"
    );

    let mut disabled = cfg;
    disabled.keyboard.repeat_enabled = false;
    cmds.clear();
    tick(&mut state, &disabled, &mut cmds, 550, sample);
    assert_eq!(key_count(&cmds, key, true), 0, "reload stops repeat");
    assert_eq!(key_count(&cmds, key, false), 0, "held key stays down");
    assert_eq!(
        repeat_haptic_count(&cmds),
        0,
        "no repeat haptic after reload"
    );

    let mut checked = 0usize;
    for now in [600u64, 900, 1500, 2500] {
        cmds.clear();
        tick(&mut state, &disabled, &mut cmds, now, sample);
        assert_eq!(
            key_count(&cmds, key, true),
            0,
            "post-reload repeat at {now}ms"
        );
        assert_eq!(repeat_haptic_count(&cmds), 0);
        checked += 1;
    }
    assert_eq!(checked, 4);

    sample.trigger_value = 0.0;
    cmds.clear();
    tick(&mut state, &disabled, &mut cmds, 2600, sample);
    assert_eq!(key_count(&cmds, key, false), 1, "release still emits KEYUP");
}
