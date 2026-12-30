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

fn accept_all(inputs: &[INPUT]) -> PlatformResult<u32> {
    Ok(u32::try_from(inputs.len()).unwrap())
}

fn tracker_state(sender: &WinInputSender) -> (bool, u8, Vec<(u16, bool)>) {
    (
        sender.tracker().has_stuck_inputs(),
        sender.tracker().pressed_mouse_mask(),
        sender.tracker().pressed_keys().to_vec(),
    )
}

#[test]
fn flush_batch_with_error_still_clears_batch() {
    let mut sender = WinInputSender::new();
    sender.queue_mouse_move(100, 200).unwrap();
    sender.queue_mouse_wheel(120).unwrap();
    assert_eq!(sender.pending_batch().len(), 2);
    let mut seen = 0;
    let res = sender.flush_batch_with(|inputs| {
        seen = inputs.len();
        Err(uipi_blocked())
    });
    assert_eq!((res, seen), (Err(uipi_blocked()), 2));
    assert!(sender.pending_batch().is_empty(), "stale events remain");
    // Next tick: only new events are dispatched.
    sender.queue_mouse_move(5, 6).unwrap();
    let mut second = 0;
    let ok = sender.flush_batch_with(|inputs| {
        second = inputs.len();
        accept_all(inputs)
    });
    assert_eq!((ok, second), (Ok(1), 1));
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
    assert_eq!(sender.flush_batch_with(accept_all), Ok(2));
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
    sender.flush_batch_with(accept_all).unwrap();
    sender.queue_mouse_move(20, 20).unwrap();
    assert_eq!(sender.pending_batch().len(), 1);
    let mut calls = 0;
    let mut captured: Vec<INPUT> = Vec::new();
    let res = sender.release_all_stuck_inputs_with(|inputs| {
        calls += 1;
        captured.extend_from_slice(inputs);
        accept_all(inputs)
    });
    assert_eq!((res, calls, captured.len()), (Ok(3), 1, 3), "Left + 2 keys");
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
    let again_res = sender.release_all_stuck_inputs_with(|_| {
        again = true;
        Ok(1)
    });
    assert_eq!(again_res, Ok(0));
    assert!(!again);
}

#[test]
fn release_all_with_error_retains_stuck_inputs_until_retry_succeeds() {
    let mut sender = WinInputSender::new();
    sender.queue_mouse_button(MouseBtn::Left, true).unwrap();
    sender.queue_key_scancode(0x1D, true, true).unwrap();
    sender.flush_batch_with(accept_all).unwrap();
    let res = sender.release_all_stuck_inputs_with(|_| Err(uipi_blocked()));
    let held = (sender.pending_batch().is_empty(), tracker_state(&sender));
    let mut retried = 0usize;
    let retry = sender.release_all_stuck_inputs_with(|i| {
        retried = i.len();
        accept_all(i)
    });
    // Retry cleared the tracker before assertions so Drop never calls the OS.
    assert_eq!(res, Err(uipi_blocked()));
    assert_eq!(held, (true, (true, 0b01, vec![(0x1D, true)])));
    assert_eq!((retry, retried), (Ok(2), 2));
    assert_eq!(tracker_state(&sender), (false, 0, Vec::new()));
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
    assert_eq!((res, called), (Ok(0), false)); // dispatch must not run
    assert!(sender.pending_batch().is_empty());
}

#[test]
fn release_all_with_partial_accept_retains_only_unaccepted_input() {
    let mut sender = WinInputSender::new();
    sender.queue_mouse_button(MouseBtn::Left, true).unwrap();
    sender.queue_key_scancode(0x1D, true, true).unwrap();
    sender.flush_batch_with(accept_all).unwrap();
    let mut first: Vec<INPUT> = Vec::new();
    let res1 = sender.release_all_stuck_inputs_with(|i| {
        first.extend_from_slice(i);
        Ok(1)
    });
    let held = tracker_state(&sender);
    let mut second: Vec<INPUT> = Vec::new();
    let res2 = sender.release_all_stuck_inputs_with(|i| {
        second.extend_from_slice(i);
        accept_all(i)
    });
    // The second call cleared the tracker before assertions for panic-safe Drop.
    assert_eq!((res1, res2), (Ok(1), Ok(1)));
    assert_eq!((first.len(), second.len()), (2, 1));
    assert_eq!(held, (true, 0, vec![(0x1D, true)]));
    assert_eq!(tracker_state(&sender), (false, 0, Vec::new()));
    unsafe {
        assert_eq!(first[0].r#type, INPUT_MOUSE);
        assert_eq!(first[0].Anonymous.mi.dwFlags, MOUSEEVENTF_LEFTUP);
        assert_eq!(first[1].r#type, INPUT_KEYBOARD);
        assert_eq!(second[0].r#type, INPUT_KEYBOARD);
        assert_eq!(first[1].Anonymous.ki.wScan, 0x1D);
        assert_eq!(second[0].Anonymous.ki.wScan, 0x1D);
        assert_eq!(
            second[0].Anonymous.ki.dwFlags,
            KEYEVENTF_KEYUP | KEYEVENTF_SCANCODE | KEYEVENTF_EXTENDEDKEY
        );
    }
}
