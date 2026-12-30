use crate::keyboard_repeat_support::*;
use domain::{KeyKind, LockKey, ModKey};

const NON_TARGET_KEYS: [(&str, KeyKind); 10] = [
    ("Shift", KeyKind::Modifier(ModKey::Shift)),
    ("Ctrl", KeyKind::Modifier(ModKey::Ctrl)),
    ("Alt", KeyKind::Modifier(ModKey::Alt)),
    ("Win", KeyKind::Modifier(ModKey::Win)),
    ("CapsLock", KeyKind::Lock(LockKey::CapsLock)),
    ("ImeToggle", KeyKind::ImeToggle),
    ("ShortcutCopy", KeyKind::ShortcutCopy),
    ("ShortcutPaste", KeyKind::ShortcutPaste),
    ("CloseKeyboard", KeyKind::CloseKeyboard),
    ("NumLock", KeyKind::Lock(LockKey::NumLock)),
];

#[test]
fn non_target_keys_never_repeat_while_held_past_delay_or_interval() {
    let mut checked_keys = 0usize;
    for (name, kind) in NON_TARGET_KEYS {
        let (cfg, mut state, mut cmds, _) = setup();
        let key = key_by_kind(&cfg, kind);
        let sample = aim(&state, &cfg, key.label, 0.9);

        cmds.clear();
        tick(&mut state, &cfg, &mut cmds, 100, sample);

        let mut checked_ticks = 0usize;
        for now in [500u64, 550, 600, 700, 1000, 1500] {
            cmds.clear();
            tick(&mut state, &cfg, &mut cmds, now, sample);
            assert_eq!(
                key_count(&cmds, key, true),
                0,
                "{name} must not emit repeated KEYDOWN at {now}ms"
            );
            assert_eq!(
                repeat_haptic_count(&cmds),
                0,
                "{name} must not emit KeyRepeat haptic at {now}ms"
            );
            if kind == KeyKind::CloseKeyboard {
                assert!(
                    !state.keyboard_visible,
                    "CloseKeyboard must hide the keyboard at {now}ms"
                );
            }
            checked_ticks += 1;
        }
        assert_eq!(checked_ticks, 6, "{name} hold ticks must run");
        checked_keys += 1;
    }
    assert_eq!(
        checked_keys,
        NON_TARGET_KEYS.len(),
        "every non-target key case must execute"
    );
}
