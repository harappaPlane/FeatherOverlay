//! PR-A (P0-01) regression tests: `WinInputSender::tracker` must track ONLY
//! events accepted by `SendInput`, never un-flushed queued events.

use domain::MouseBtn;
use platform_win::{PlatformError, PlatformResult, WinInputSender};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_KEYBOARD, INPUT_MOUSE, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, KEYEVENTF_SCANCODE,
    MOUSEEVENTF_LEFTUP,
};

fn uipi_blocked() -> PlatformError {
    PlatformError::Win32Error {
        op: "SendInput",
        code: 5,
        message: "blocked by UIPI".to_string(),
    }
}

#[test]
fn down_flush_queue_up_then_release_all_sends_up_to_os() {
    let mut sender = WinInputSender::new();

    // Tick 1: press Left mouse + L-Shift + Right arrow, and flush to OS.
    sender.queue_mouse_button(MouseBtn::Left, true).unwrap();
    sender.queue_key_scancode(0x2A, false, true).unwrap();
    sender.queue_key_scancode(0x4D, true, true).unwrap();
    assert!(
        !sender.tracker().has_stuck_inputs(),
        "queued events must NOT be recorded in tracker before flush"
    );

    let sent = sender
        .flush_batch_with(|inputs| Ok(u32::try_from(inputs.len()).unwrap()))
        .unwrap();
    assert_eq!(sent, 3);
    assert!(sender.tracker().has_stuck_inputs());

    // Tick 2 (desktop hide): domain queues UP events and then emits ReleaseAllInputs
    // in the same tick before flush_batch() runs.
    sender.queue_mouse_button(MouseBtn::Left, false).unwrap();
    sender.queue_key_scancode(0x2A, false, false).unwrap();
    sender.queue_key_scancode(0x4D, true, false).unwrap();
    assert!(
        sender.tracker().has_stuck_inputs(),
        "un-flushed UP events must NOT clear tracker before SendInput accepts them"
    );

    let mut released: Vec<INPUT> = Vec::new();
    let rel_count = sender
        .release_all_stuck_inputs_with(|inputs| {
            released.extend_from_slice(inputs);
            Ok(u32::try_from(inputs.len()).unwrap())
        })
        .unwrap();

    assert_eq!(rel_count, 3, "OS must receive all 3 UP events");
    assert_eq!(released.len(), 3);
    assert!(sender.pending_batch().is_empty());
    assert!(!sender.tracker().has_stuck_inputs());

    unsafe {
        assert_eq!(released[0].r#type, INPUT_MOUSE);
        assert_eq!(released[0].Anonymous.mi.dwFlags, MOUSEEVENTF_LEFTUP);
        let keys: Vec<(u16, bool)> = released[1..]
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
}

#[test]
fn partial_and_failed_flush_only_record_accepted_prefix_in_tracker() {
    let mut sender = WinInputSender::new();

    // Failed flush: Err must NOT record any pressed state.
    sender.queue_mouse_button(MouseBtn::Left, true).unwrap();
    sender.queue_key_scancode(0x1E, false, true).unwrap();
    let err: PlatformResult<u32> = sender.flush_batch_with(|_| Err(uipi_blocked()));
    assert_eq!(err, Err(uipi_blocked()));
    assert!(sender.pending_batch().is_empty());
    assert!(
        !sender.tracker().has_stuck_inputs(),
        "failed SendInput must not mark inputs as stuck"
    );

    // Partial acceptance: [Move, LeftDown, KeyDown(0x2A)], OS accepts only first 2.
    sender.queue_mouse_move(100, 200).unwrap();
    sender.queue_mouse_button(MouseBtn::Left, true).unwrap();
    sender.queue_key_scancode(0x2A, false, true).unwrap();
    let sent = sender.flush_batch_with(|_| Ok(2)).unwrap();
    assert_eq!(sent, 2);
    assert_eq!(sender.tracker().pressed_mouse_mask(), 0b01);
    assert!(
        sender.tracker().pressed_keys().is_empty(),
        "unaccepted 3rd event (KeyDown) must NOT be tracked"
    );

    // Partial acceptance of UP: [LeftUp] returns sent=0 -> Left must still be tracked!
    sender.queue_mouse_button(MouseBtn::Left, false).unwrap();
    let sent_up = sender.flush_batch_with(|_| Ok(0)).unwrap();
    assert_eq!(sent_up, 0);
    assert_eq!(
        sender.tracker().pressed_mouse_mask(),
        0b01,
        "unaccepted UP must leave Left button tracked as pressed"
    );

    // Clean up via release_all_stuck_inputs_with so Drop never calls real OS SendInput.
    let rel = sender
        .release_all_stuck_inputs_with(|i| Ok(u32::try_from(i.len()).unwrap()))
        .unwrap();
    assert_eq!(rel, 1);
    assert!(!sender.tracker().has_stuck_inputs());
}
