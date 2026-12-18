//! PR-A (P0-10, P1-05) tests:
//! - `should_refresh_monitors` retries when monitors exist but capture is inactive.
//! - `ctrl_c` shutdown-complete barrier wakes waiters promptly and times out cleanly.
//! - `emergency_release_all_inputs_with` releases OS-accepted stuck inputs atomically.

use std::time::{Duration, Instant};

use app::{
    is_shutdown_complete, mark_shutdown_complete, reset_stop_flag, should_refresh_monitors,
    wait_for_shutdown_complete,
};
use domain::MouseBtn;
use platform_win::{WinInputSender, emergency_release_all_inputs_with};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_KEYBOARD, INPUT_MOUSE, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, KEYEVENTF_SCANCODE,
    MOUSEEVENTF_LEFTUP,
};

struct ResetStopOnDrop;

impl Drop for ResetStopOnDrop {
    fn drop(&mut self) {
        reset_stop_flag();
    }
}

#[test]
fn should_refresh_monitors_retries_when_capture_missing_despite_unchanged_hash() {
    // P0-10 core regression: transient switch_monitor failure left capture inactive
    // while monitors exist and layout_hash is unchanged. Must retry!
    assert!(should_refresh_monitors(false, false, true, false));

    // Steady state: monitors exist, active capture running, no close/layout change -> no-op.
    assert!(!should_refresh_monitors(false, false, true, true));

    // No monitors connected and no close/layout change -> nothing to capture.
    assert!(!should_refresh_monitors(false, false, false, false));

    // Monitor closed or layout changed always triggers refresh.
    assert!(should_refresh_monitors(true, false, true, true));
    assert!(should_refresh_monitors(false, true, true, true));
    assert!(should_refresh_monitors(true, true, false, false));
}

#[test]
fn shutdown_complete_signal_wakes_waiter_and_times_out_when_unmarked() {
    let _guard = ResetStopOnDrop;

    reset_stop_flag();
    assert!(!is_shutdown_complete());

    // Without mark_shutdown_complete, waiter times out cleanly.
    let timed_out = wait_for_shutdown_complete(Duration::from_millis(40));
    assert!(!timed_out);

    // Background thread marks shutdown complete -> waiter wakes promptly.
    let worker = std::thread::spawn(|| {
        std::thread::sleep(Duration::from_millis(50));
        mark_shutdown_complete();
    });
    let started = Instant::now();
    let signaled = wait_for_shutdown_complete(Duration::from_secs(2));
    let elapsed = started.elapsed();
    worker.join().expect("shutdown marker thread");

    assert!(signaled);
    assert!(is_shutdown_complete());
    assert!(
        elapsed < Duration::from_millis(800),
        "wait_for_shutdown_complete took too long: {elapsed:?}"
    );
}

#[test]
fn emergency_release_flushes_accepted_pressed_inputs_from_global_state() {
    // Clear any residual emergency state from prior tests first.
    let _ = emergency_release_all_inputs_with(|i| Ok(u32::try_from(i.len()).unwrap()));

    let mut sender = WinInputSender::new();
    sender.queue_mouse_button(MouseBtn::Left, true).unwrap();
    sender.queue_key_scancode(0x1D, true, true).unwrap(); // R-Ctrl
    // Before flush, emergency state must have nothing to release.
    assert_eq!(
        emergency_release_all_inputs_with(|i| Ok(u32::try_from(i.len()).unwrap())).unwrap(),
        0
    );

    // Flush DOWN events -> global emergency state records them.
    assert_eq!(
        sender
            .flush_batch_with(|i| Ok(u32::try_from(i.len()).unwrap()))
            .unwrap(),
        2
    );

    // Simulate panic hook calling emergency_release_all_inputs_with.
    let mut captured: Vec<INPUT> = Vec::new();
    let released = emergency_release_all_inputs_with(|inputs| {
        captured.extend_from_slice(inputs);
        Ok(u32::try_from(inputs.len()).unwrap())
    })
    .unwrap();
    assert_eq!(released, 2);
    assert_eq!(captured.len(), 2);
    unsafe {
        assert_eq!(captured[0].r#type, INPUT_MOUSE);
        assert_eq!(captured[0].Anonymous.mi.dwFlags, MOUSEEVENTF_LEFTUP);
        assert_eq!(captured[1].r#type, INPUT_KEYBOARD);
        assert_eq!(captured[1].Anonymous.ki.wScan, 0x1D);
        assert!(captured[1].Anonymous.ki.dwFlags.contains(KEYEVENTF_KEYUP));
        assert!(
            captured[1]
                .Anonymous
                .ki
                .dwFlags
                .contains(KEYEVENTF_SCANCODE)
        );
        assert!(
            captured[1]
                .Anonymous
                .ki
                .dwFlags
                .contains(KEYEVENTF_EXTENDEDKEY)
        );
    }

    // Second emergency release is idempotent (0 events).
    assert_eq!(
        emergency_release_all_inputs_with(|i| Ok(u32::try_from(i.len()).unwrap())).unwrap(),
        0
    );

    // Clean sender tracker so Drop never invokes real OS SendInput.
    let _ = sender.release_all_stuck_inputs_with(|i| Ok(u32::try_from(i.len()).unwrap()));
}
