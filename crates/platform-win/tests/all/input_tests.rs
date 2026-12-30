use domain::MouseBtn;
use platform_win::{
    InputBatch, InputTracker, MAX_INPUT_BATCH, MAX_TRACKED_KEYS, WinInputSender,
    build_key_scancode_input, build_mouse_button_input, build_mouse_move_input,
    build_mouse_wheel_input,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT_KEYBOARD, INPUT_MOUSE, KEYBD_EVENT_FLAGS, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP,
    KEYEVENTF_SCANCODE, MOUSEEVENTF_ABSOLUTE, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP,
    MOUSEEVENTF_MOVE, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, MOUSEEVENTF_VIRTUALDESK,
    MOUSEEVENTF_WHEEL, VIRTUAL_KEY,
};

#[test]
fn mouse_move_button_and_wheel_builders_set_expected_flags_and_clamping() {
    let mv = build_mouse_move_input(32768, 16384);
    assert_eq!(mv.r#type, INPUT_MOUSE);
    unsafe {
        assert_eq!(mv.Anonymous.mi.dx, 32768);
        assert_eq!(mv.Anonymous.mi.dy, 16384);
        assert_eq!(
            mv.Anonymous.mi.dwFlags,
            MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK
        );
    }

    let clamped = build_mouse_move_input(-50, 99999);
    unsafe {
        assert_eq!(clamped.Anonymous.mi.dx, 0);
        assert_eq!(clamped.Anonymous.mi.dy, 65535);
    }

    let l_down = build_mouse_button_input(MouseBtn::Left, true);
    let l_up = build_mouse_button_input(MouseBtn::Left, false);
    let r_down = build_mouse_button_input(MouseBtn::Right, true);
    let r_up = build_mouse_button_input(MouseBtn::Right, false);
    unsafe {
        assert_eq!(l_down.Anonymous.mi.dwFlags, MOUSEEVENTF_LEFTDOWN);
        assert_eq!(l_up.Anonymous.mi.dwFlags, MOUSEEVENTF_LEFTUP);
        assert_eq!(r_down.Anonymous.mi.dwFlags, MOUSEEVENTF_RIGHTDOWN);
        assert_eq!(r_up.Anonymous.mi.dwFlags, MOUSEEVENTF_RIGHTUP);
    }

    let wheel_up = build_mouse_wheel_input(120);
    let wheel_dn = build_mouse_wheel_input(-120);
    unsafe {
        assert_eq!(wheel_up.Anonymous.mi.dwFlags, MOUSEEVENTF_WHEEL);
        assert_eq!(wheel_up.Anonymous.mi.mouseData, 120);
        assert_eq!(wheel_dn.Anonymous.mi.dwFlags, MOUSEEVENTF_WHEEL);
        assert_eq!(wheel_dn.Anonymous.mi.mouseData, (-120_i32) as u32);
    }
}

#[test]
fn atomic_batch_combines_move_and_button_and_respects_capacity() {
    let mut batch = InputBatch::new();
    assert!(batch.is_empty());

    assert!(batch.push_mouse_move(12345, 54321));
    assert!(batch.push_mouse_button(MouseBtn::Left, true));
    assert_eq!(batch.len(), 2);

    let slice = batch.as_slice();
    assert_eq!(slice[0].r#type, INPUT_MOUSE);
    assert_eq!(slice[1].r#type, INPUT_MOUSE);
    unsafe {
        assert_eq!(slice[0].Anonymous.mi.dx, 12345);
        assert_eq!(slice[0].Anonymous.mi.dy, 54321);
        assert_eq!(
            slice[0].Anonymous.mi.dwFlags,
            MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK
        );
        assert_eq!(slice[1].Anonymous.mi.dwFlags, MOUSEEVENTF_LEFTDOWN);
    }

    batch.clear();
    assert!(batch.is_empty());
    for i in 0..MAX_INPUT_BATCH {
        assert!(batch.push_mouse_move(i as i32, i as i32));
    }
    assert!(!batch.push_mouse_wheel(120));
    assert_eq!(batch.len(), MAX_INPUT_BATCH);
}

#[test]
fn key_scancode_builder_handles_normal_and_all_extended_keys() {
    let normal_down = build_key_scancode_input(0x1E, false, true);
    let normal_up = build_key_scancode_input(0x1E, false, false);
    assert_eq!(normal_down.r#type, INPUT_KEYBOARD);
    unsafe {
        assert_eq!(normal_down.Anonymous.ki.wVk, VIRTUAL_KEY(0));
        assert_eq!(normal_down.Anonymous.ki.wScan, 0x1E);
        assert_eq!(normal_down.Anonymous.ki.dwFlags, KEYEVENTF_SCANCODE);
        assert_eq!(
            normal_up.Anonymous.ki.dwFlags,
            KEYEVENTF_SCANCODE | KEYEVENTF_KEYUP
        );
    }

    // Arrows, Home, End, PgUp, PgDn, Insert, Delete, R-Ctrl, R-Alt
    let extended_scancodes: [u16; 12] = [
        0x48, 0x50, 0x4B, 0x4D, 0x47, 0x4F, 0x49, 0x51, 0x52, 0x53, 0x1D, 0x38,
    ];
    for sc in extended_scancodes {
        let down = build_key_scancode_input(sc, true, true);
        let up = build_key_scancode_input(sc, true, false);
        unsafe {
            assert_eq!(down.Anonymous.ki.wScan, sc);
            assert_eq!(
                down.Anonymous.ki.dwFlags,
                KEYEVENTF_SCANCODE | KEYEVENTF_EXTENDEDKEY
            );
            assert_eq!(
                up.Anonymous.ki.dwFlags,
                KEYEVENTF_SCANCODE | KEYEVENTF_EXTENDEDKEY | KEYEVENTF_KEYUP
            );
        }
    }
}

#[test]
fn input_tracker_releases_all_stuck_inputs_without_duplicates() {
    let mut tracker = InputTracker::new();
    assert!(!tracker.has_stuck_inputs());

    // Duplicate press & unpressed release should be safe and deduplicated.
    tracker.record_mouse_button(MouseBtn::Left, true);
    tracker.record_mouse_button(MouseBtn::Left, true);
    tracker.record_mouse_button(MouseBtn::Right, true);
    tracker.record_key_scancode(0x2A, false, true); // L-Shift
    tracker.record_key_scancode(0x2A, false, true); // duplicate
    tracker.record_key_scancode(0x1D, false, true); // L-Ctrl
    tracker.record_key_scancode(0x1D, true, true); // R-Ctrl (distinct extended flag)
    tracker.record_key_scancode(0x48, true, true); // Up arrow
    tracker.record_key_scancode(0x99, false, false); // release unpressed key -> no-op
    tracker.record_key_scancode(0x2A, false, false); // released before drain

    assert!(tracker.has_stuck_inputs());
    assert_eq!(tracker.pressed_mouse_mask(), 0b11);
    let keys = tracker.pressed_keys();
    assert_eq!(keys.len(), 3);
    assert!(keys.contains(&(0x1D, false)));
    assert!(keys.contains(&(0x1D, true)));
    assert!(keys.contains(&(0x48, true)));

    let mut release_batch = InputBatch::new();
    tracker.drain_release_inputs(&mut release_batch);

    assert!(!tracker.has_stuck_inputs());
    assert_eq!(tracker.pressed_mouse_mask(), 0);
    assert!(tracker.pressed_keys().is_empty());
    // 2 mouse buttons + 3 keys = 5 release events.
    assert_eq!(release_batch.len(), 5);

    let items = release_batch.as_slice();
    unsafe {
        assert_eq!(items[0].Anonymous.mi.dwFlags, MOUSEEVENTF_LEFTUP);
        assert_eq!(items[1].Anonymous.mi.dwFlags, MOUSEEVENTF_RIGHTUP);
        let released_keys: Vec<(u16, KEYBD_EVENT_FLAGS)> = items[2..]
            .iter()
            .map(|inp| (inp.Anonymous.ki.wScan, inp.Anonymous.ki.dwFlags))
            .collect();
        assert!(released_keys.contains(&(0x1D, KEYEVENTF_SCANCODE | KEYEVENTF_KEYUP)));
        assert!(released_keys.contains(&(
            0x1D,
            KEYEVENTF_SCANCODE | KEYEVENTF_EXTENDEDKEY | KEYEVENTF_KEYUP
        )));
        assert!(released_keys.contains(&(
            0x48,
            KEYEVENTF_SCANCODE | KEYEVENTF_EXTENDEDKEY | KEYEVENTF_KEYUP
        )));
    }

    // Second drain must emit zero events (no double release).
    let mut second_batch = InputBatch::new();
    tracker.drain_release_inputs(&mut second_batch);
    assert!(second_batch.is_empty());
}

#[test]
fn input_tracker_caps_tracked_keys_and_sender_queues_safely_without_sending() {
    let mut tracker = InputTracker::new();
    for i in 0..(MAX_TRACKED_KEYS + 4) {
        tracker.record_key_scancode(i as u16, false, true);
    }
    assert_eq!(tracker.pressed_keys().len(), MAX_TRACKED_KEYS);

    // Inspect WinInputSender batching without calling flush_batch() or leaving
    // stuck inputs on Drop (so OS SendInput is never invoked by tests).
    let mut sender = WinInputSender::new();
    assert_eq!(sender.release_all_stuck_inputs().unwrap(), 0);
    sender.queue_mouse_move(1000, 2000).unwrap();
    sender.queue_mouse_wheel(0).unwrap(); // zero wheel delta is skipped
    sender.queue_mouse_button(MouseBtn::Left, true).unwrap();
    assert!(!sender.tracker().has_stuck_inputs());
    sender.queue_mouse_button(MouseBtn::Left, false).unwrap();
    assert!(!sender.tracker().has_stuck_inputs());
    assert_eq!(sender.pending_batch().len(), 3);
}
