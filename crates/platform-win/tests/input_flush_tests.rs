//! `WinInputSender` flush/release tests. Every dispatch goes through the
//! `*_with` closure hooks, so the real OS `SendInput` is never invoked. Each
//! test also ends with an empty tracker so `Drop` has nothing to release.

use domain::MouseBtn;
use platform_win::{PlatformError, PlatformResult, WinInputSender};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_KEYBOARD, INPUT_MOUSE, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, KEYEVENTF_SCANCODE,
    MOUSEEVENTF_LEFTUP, MOUSEEVENTF_RIGHTUP,
};

fn uipi_blocked() -> PlatformError {
    PlatformError::Win32Error {
        op: "SendInput",
        code: 5, // ERROR_ACCESS_DENIED
        message: "blocked by UIPI".to_string(),
    }
}

#[test]
fn flush_batch_with_error_still_clears_batch() {
    let mut sender = WinInputSender::new();
    sender.queue_mouse_move(100, 200).unwrap();
    sender.queue_mouse_wheel(120).unwrap();
    assert_eq!(sender.pending_batch().len(), 2);

    let mut seen = 0;
    let res = sender.flush_batch_with(|inputs: &[INPUT]| -> PlatformResult<u32> {
        seen = inputs.len();
        Err(uipi_blocked())
    });
    assert_eq!(res, Err(uipi_blocked()));
    assert_eq!(seen, 2);
    assert!(
        sender.pending_batch().is_empty(),
        "stale events must not remain"
    );

    // Next tick: only new events are dispatched.
    sender.queue_mouse_move(5, 6).unwrap();
    let mut second = 0;
    let ok = sender.flush_batch_with(|inputs| {
        second = inputs.len();
        Ok(u32::try_from(inputs.len()).unwrap())
    });
    assert_eq!(ok, Ok(1));
    assert_eq!(second, 1, "no leftover events from the failed flush");
    assert!(sender.pending_batch().is_empty());
}

#[test]
fn flush_batch_with_success_and_empty_batch() {
    let mut sender = WinInputSender::new();
    let mut called = false;
    let res = sender.flush_batch_with(|_| {
        called = true;
        Ok(99)
    });
    assert_eq!(res, Ok(0));
    assert!(!called, "empty batch must not dispatch");

    sender.queue_mouse_move(1, 2).unwrap();
    sender.queue_mouse_wheel(-120).unwrap();
    assert_eq!(sender.flush_batch_with(|i| Ok(i.len() as u32)), Ok(2));
    assert!(sender.pending_batch().is_empty());
}

#[test]
fn release_all_with_sends_only_up_events_once_and_discards_pending() {
    let mut sender = WinInputSender::new();
    sender.queue_mouse_move(10, 10).unwrap();
    sender.queue_mouse_button(MouseBtn::Left, true).unwrap();
    sender.queue_mouse_button(MouseBtn::Right, true).unwrap();
    sender.queue_mouse_button(MouseBtn::Right, false).unwrap(); // not stuck
    sender.queue_key_scancode(0x2A, false, true).unwrap(); // L-Shift stuck
    sender.queue_key_scancode(0x4D, true, true).unwrap(); // Right arrow stuck
    sender.queue_key_scancode(0x1E, false, true).unwrap();
    sender.queue_key_scancode(0x1E, false, false).unwrap(); // not stuck
    sender.queue_mouse_wheel(120).unwrap();
    assert!(sender.pending_batch().len() >= 8);
    // Flush so the OS accepts the DOWN events into the tracker.
    sender
        .flush_batch_with(|inputs| Ok(u32::try_from(inputs.len()).unwrap()))
        .unwrap();
    // Queue another pending move that should be discarded by release_all.
    sender.queue_mouse_move(20, 20).unwrap();
    assert_eq!(sender.pending_batch().len(), 1);

    let mut calls = 0;
    let mut captured: Vec<INPUT> = Vec::new();
    let res = sender.release_all_stuck_inputs_with(|inputs| {
        calls += 1;
        captured.extend_from_slice(inputs);
        Ok(u32::try_from(inputs.len()).unwrap())
    });

    assert_eq!(res, Ok(3), "Left button + 2 keys");
    assert_eq!(calls, 1, "exactly one atomic dispatch");
    assert_eq!(captured.len(), 3);
    assert!(sender.pending_batch().is_empty(), "pending batch discarded");
    assert!(!sender.tracker().has_stuck_inputs());

    unsafe {
        assert_eq!(captured[0].r#type, INPUT_MOUSE);
        assert_eq!(captured[0].Anonymous.mi.dwFlags, MOUSEEVENTF_LEFTUP);
        assert_ne!(captured[0].Anonymous.mi.dwFlags, MOUSEEVENTF_RIGHTUP);
        let keys: Vec<_> = captured[1..]
            .iter()
            .map(|i| {
                assert_eq!(i.r#type, INPUT_KEYBOARD);
                assert!(i.Anonymous.ki.dwFlags.contains(KEYEVENTF_KEYUP));
                assert!(i.Anonymous.ki.dwFlags.contains(KEYEVENTF_SCANCODE));
                (
                    i.Anonymous.ki.wScan,
                    i.Anonymous.ki.dwFlags.contains(KEYEVENTF_EXTENDEDKEY),
                )
            })
            .collect();
        assert!(keys.contains(&(0x2A, false)));
        assert!(keys.contains(&(0x4D, true)));
    }

    // Nothing left: a second release must not dispatch at all.
    let mut again = false;
    assert_eq!(
        sender.release_all_stuck_inputs_with(|_| {
            again = true;
            Ok(1)
        }),
        Ok(0)
    );
    assert!(!again);
}

#[test]
fn release_all_with_error_is_safe_and_clears_state() {
    let mut sender = WinInputSender::new();
    sender.queue_mouse_button(MouseBtn::Left, true).unwrap();
    sender.queue_key_scancode(0x1D, true, true).unwrap();
    sender
        .flush_batch_with(|inputs| Ok(u32::try_from(inputs.len()).unwrap()))
        .unwrap();

    let res = sender.release_all_stuck_inputs_with(|_| Err(uipi_blocked()));
    assert_eq!(res, Err(uipi_blocked()));
    assert!(sender.pending_batch().is_empty());
    assert!(!sender.tracker().has_stuck_inputs());
    assert_eq!(sender.tracker().pressed_mouse_mask(), 0);
    assert!(sender.tracker().pressed_keys().is_empty());

    // Sender stays usable after the failure.
    sender.queue_mouse_move(1, 1).unwrap();
    assert_eq!(sender.pending_batch().len(), 1);
}

#[test]
fn release_all_with_only_pending_nonstuck_events_discards_without_dispatch() {
    let mut sender = WinInputSender::new();
    sender.queue_mouse_move(1, 1).unwrap();
    sender.queue_mouse_wheel(120).unwrap();
    let mut called = false;
    let res = sender.release_all_stuck_inputs_with(|_| {
        called = true;
        Ok(1)
    });
    assert_eq!(res, Ok(0));
    assert!(!called);
    assert!(sender.pending_batch().is_empty());
}
