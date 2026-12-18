//! PR-A (P0-02, P1-05) tests:
//! - `poll_events_from_table` ignores `VREvent_ProcessQuit (701)` and only
//!   acknowledges/quits on `VREvent_Quit (700)`.
//! - `sleep_interruptible` wakes promptly on stop signal instead of blocking 2000ms.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use vr_openvr::context::{VrEventAction, poll_events_from_table, sleep_interruptible};
use vr_openvr::openvr_capi::{
    VR_EVENT_PROCESS_QUIT, VR_EVENT_QUIT, VR_IVRSystem_FnTable, VREvent_t,
};

#[derive(Default)]
struct MockSysState {
    events: VecDeque<u32>,
    ack_quit_calls: usize,
    poll_calls: usize,
}

thread_local! {
    static MOCK_SYS: RefCell<MockSysState> = RefCell::new(MockSysState::default());
}

unsafe extern "system" fn mock_poll_next_event(event: *mut VREvent_t, size: u32) -> bool {
    assert_eq!(size as usize, std::mem::size_of::<VREvent_t>());
    MOCK_SYS.with(|cell| {
        let mut st = cell.borrow_mut();
        st.poll_calls += 1;
        if let Some(ev_type) = st.events.pop_front() {
            unsafe {
                (*event).eventType = ev_type;
            }
            true
        } else {
            false
        }
    })
}

unsafe extern "system" fn mock_ack_quit_exiting() {
    MOCK_SYS.with(|cell| {
        cell.borrow_mut().ack_quit_calls += 1;
    });
}

fn make_mock_sys_table() -> VR_IVRSystem_FnTable {
    let mut tbl: VR_IVRSystem_FnTable = unsafe { std::mem::zeroed() };
    tbl.PollNextEvent = Some(mock_poll_next_event);
    tbl.AcknowledgeQuit_Exiting = Some(mock_ack_quit_exiting);
    tbl
}

fn reset_sys(events: &[u32]) {
    MOCK_SYS.with(|cell| {
        *cell.borrow_mut() = MockSysState {
            events: events.iter().copied().collect(),
            ack_quit_calls: 0,
            poll_calls: 0,
        };
    });
}

#[test]
fn poll_events_ignores_process_quit_and_does_not_ack_exit() {
    let tbl = make_mock_sys_table();

    // Another VR app (e.g. VRChat / SteamVR Home) exits -> VREvent_ProcessQuit (701).
    reset_sys(&[VR_EVENT_PROCESS_QUIT, VR_EVENT_PROCESS_QUIT]);
    let action = poll_events_from_table(&tbl);
    assert_eq!(action, VrEventAction::Continue);
    MOCK_SYS.with(|cell| {
        let st = cell.borrow();
        assert_eq!(
            st.ack_quit_calls, 0,
            "VREvent_ProcessQuit must NOT call AcknowledgeQuit_Exiting"
        );
        assert!(st.events.is_empty(), "all queued events must be drained");
    });

    // Empty queue -> Continue, no Ack.
    reset_sys(&[]);
    assert_eq!(poll_events_from_table(&tbl), VrEventAction::Continue);
    MOCK_SYS.with(|cell| assert_eq!(cell.borrow().ack_quit_calls, 0));
}

#[test]
fn poll_events_quits_and_acks_only_on_vr_event_quit() {
    let tbl = make_mock_sys_table();

    // Exact VREvent_Quit (700) -> Quit + AcknowledgeQuit_Exiting once.
    reset_sys(&[VR_EVENT_QUIT]);
    assert_eq!(poll_events_from_table(&tbl), VrEventAction::Quit);
    MOCK_SYS.with(|cell| assert_eq!(cell.borrow().ack_quit_calls, 1));

    // Mixed queue: ProcessQuit + unrelated + Quit + ProcessQuit -> drains all, Acks once.
    reset_sys(&[
        VR_EVENT_PROCESS_QUIT,
        100,
        VR_EVENT_QUIT,
        VR_EVENT_PROCESS_QUIT,
    ]);
    assert_eq!(poll_events_from_table(&tbl), VrEventAction::Quit);
    MOCK_SYS.with(|cell| {
        let st = cell.borrow();
        assert_eq!(st.ack_quit_calls, 1);
        assert!(st.events.is_empty());
    });
}

#[test]
fn sleep_interruptible_wakes_promptly_on_stop_signal() {
    let stop = Arc::new(AtomicBool::new(false));
    let stop_bg = Arc::clone(&stop);
    let handle = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(80));
        stop_bg.store(true, Ordering::Release);
    });

    let started = Instant::now();
    let completed = sleep_interruptible(Duration::from_millis(2000), &mut || {
        stop.load(Ordering::Acquire)
    });
    let elapsed = started.elapsed();
    handle.join().expect("stopper thread");

    assert!(!completed, "sleep_interruptible must report interruption");
    assert!(
        elapsed < Duration::from_millis(800),
        "expected prompt wakeup (<800ms), took {elapsed:?}"
    );

    // Non-interrupted short sleep completes normally.
    let finished = sleep_interruptible(Duration::from_millis(20), &mut || false);
    assert!(finished);
}
