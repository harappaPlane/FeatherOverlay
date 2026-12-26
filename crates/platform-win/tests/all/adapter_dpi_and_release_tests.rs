//! Pack H reliability tests for `platform-win`:
//! pre-allocated deferred release capacity, invalid DXGI adapter rejection,
//! WGC preferred-adapter getter/setter, PMv2 probe, and non-mutating release
//! collection.

use domain::MouseBtn;
use platform_win::{
    D3dContext, DelayedReleaseQueue, InputBatch, InputTracker, WgcCapturer,
    enable_per_monitor_dpi_awareness_v2, is_current_thread_pmv2,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT_KEYBOARD, INPUT_MOUSE, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, KEYEVENTF_SCANCODE,
    MOUSEEVENTF_LEFTUP, MOUSEEVENTF_RIGHTUP,
};

#[test]
fn delayed_release_queue_new_preallocates_capacity() {
    let queue: DelayedReleaseQueue<u32> = DelayedReleaseQueue::new(3);
    assert!(
        queue.capacity() >= 8,
        "expected pre-allocated capacity >= 8, got {}",
        queue.capacity()
    );
    assert_eq!(queue.delay_frames(), 3);
    assert!(queue.is_empty());

    let default_queue: DelayedReleaseQueue<u32> = DelayedReleaseQueue::default();
    assert!(default_queue.capacity() >= 8);
}

#[test]
fn d3d_context_new_on_adapter_rejects_invalid_adapter() {
    let invalid = D3dContext::new_on_adapter(Some(999));
    assert!(
        invalid.is_err(),
        "adapter index 999 must return Err, got Ok device"
    );

    let ctx = D3dContext::new_on_adapter(None)
        .expect("new_on_adapter(None) should create a hardware D3D11 device");
    assert!(ctx.check_device_status().is_ok());
    assert!(!ctx.is_device_lost());
}

#[test]
fn wgc_capturer_preferred_adapter_getter_and_setter() {
    let d3d = D3dContext::new().expect("hardware D3D11 context required for WGC test");
    let mut capturer = WgcCapturer::new(d3d, 30);

    capturer.set_preferred_adapter(Some(1));
    assert_eq!(capturer.preferred_adapter(), Some(1));
    capturer.set_preferred_adapter(Some(2));
    assert_eq!(capturer.preferred_adapter(), Some(2));
    capturer.set_preferred_adapter(None);
    assert_eq!(capturer.preferred_adapter(), None);
}

#[test]
fn current_thread_pmv2_probe_reflects_enabled_awareness() {
    enable_per_monitor_dpi_awareness_v2().expect("enabling PMv2 should succeed");
    assert!(is_current_thread_pmv2());
    assert!(
        is_current_thread_pmv2(),
        "PMv2 probe must be stable across repeated calls"
    );
}

#[test]
fn collect_release_inputs_populates_batch_without_mutating_tracker() {
    let mut tracker = InputTracker::new();
    tracker.record_mouse_button(MouseBtn::Left, true);
    tracker.record_mouse_button(MouseBtn::Right, true);
    tracker.record_key_scancode(0x2A, false, true);
    tracker.record_key_scancode(0x4D, true, true);

    let mut batch = InputBatch::new();
    tracker.collect_release_inputs(&mut batch);

    // Tracker state must remain intact for retries and panic/emergency release.
    assert!(tracker.has_stuck_inputs());
    assert_eq!(tracker.pressed_mouse_mask(), 0b11);
    assert_eq!(tracker.pressed_keys().len(), 2);
    assert!(tracker.pressed_keys().contains(&(0x2A, false)));
    assert!(tracker.pressed_keys().contains(&(0x4D, true)));

    assert_eq!(batch.len(), 4);
    unsafe {
        let slice = batch.as_slice();
        assert_eq!(slice[0].r#type, INPUT_MOUSE);
        assert_eq!(slice[0].Anonymous.mi.dwFlags, MOUSEEVENTF_LEFTUP);
        assert_eq!(slice[1].r#type, INPUT_MOUSE);
        assert_eq!(slice[1].Anonymous.mi.dwFlags, MOUSEEVENTF_RIGHTUP);
        for input in &slice[2..] {
            assert_eq!(input.r#type, INPUT_KEYBOARD);
            assert!(input.Anonymous.ki.dwFlags.contains(KEYEVENTF_KEYUP));
            assert!(input.Anonymous.ki.dwFlags.contains(KEYEVENTF_SCANCODE));
        }
        let keys: Vec<_> = slice[2..]
            .iter()
            .map(|input| {
                (
                    input.Anonymous.ki.wScan,
                    input.Anonymous.ki.dwFlags.contains(KEYEVENTF_EXTENDEDKEY),
                )
            })
            .collect();
        assert!(keys.contains(&(0x2A, false)));
        assert!(keys.contains(&(0x4D, true)));
    }

    // Repeated collection yields identical release events while still pressed.
    let mut again = InputBatch::new();
    tracker.collect_release_inputs(&mut again);
    assert_eq!(again.len(), batch.len());
    assert!(tracker.has_stuck_inputs());
    assert_eq!(tracker.pressed_mouse_mask(), 0b11);
    assert_eq!(tracker.pressed_keys().len(), 2);

    // Empty tracker produces no release events.
    let mut empty = InputBatch::new();
    InputTracker::new().collect_release_inputs(&mut empty);
    assert!(empty.is_empty());
}
