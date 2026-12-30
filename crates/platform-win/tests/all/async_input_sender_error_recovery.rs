use std::sync::mpsc;

use domain::MouseBtn;
use platform_win::AsyncWinInputSender;

use crate::async_input_mock::{
    DispatchAttempt, RecordedEvent, injected_error, record_events, recv_attempt, send_attempt,
};

#[test]
fn dispatch_error_does_not_track_rejected_press_or_kill_worker() {
    let (tx, rx) = mpsc::channel();
    let mut fail_next = true;
    let mut seen = Vec::new();
    {
        let mut sender = AsyncWinInputSender::with_dispatcher(move |slice| {
            let events = record_events(slice);
            if fail_next {
                fail_next = false;
                send_attempt(&tx, events, true);
                return Err(injected_error());
            }
            send_attempt(&tx, events, false);
            Ok(slice.len() as u32)
        });

        sender.queue_mouse_button(MouseBtn::Left, true).unwrap();
        sender.flush_batch().unwrap();
        let rejected = recv_attempt(&rx);
        assert_eq!(rejected.events, vec![RecordedEvent::LeftDown]);
        assert!(rejected.failed);
        seen.extend(rejected.events);

        sender.queue_mouse_move(123, 456).unwrap();
        sender.flush_batch().unwrap();
        let moved = recv_attempt(&rx);
        assert_eq!(moved.events, vec![RecordedEvent::Move(123, 456)]);
        assert!(!moved.failed);
        seen.extend(moved.events);

        sender.queue_mouse_button(MouseBtn::Right, true).unwrap();
        sender.queue_mouse_button(MouseBtn::Right, false).unwrap();
        sender.flush_batch().unwrap();
        let click = recv_attempt(&rx);
        assert_eq!(
            click.events,
            vec![RecordedEvent::RightDown, RecordedEvent::RightUp]
        );
        assert!(!click.failed);
        seen.extend(click.events);
    }
    for attempt in rx.try_iter() {
        seen.extend(attempt.events);
    }
    assert!(
        !seen.contains(&RecordedEvent::LeftUp),
        "rejected left press produced a spurious LeftUp on Drop: {seen:?}"
    );
}

#[test]
fn failed_release_all_keeps_button_tracked_for_next_release_call() {
    let (tx, rx) = mpsc::channel();
    let mut failed_once = false;
    {
        let mut sender = AsyncWinInputSender::with_dispatcher(move |slice| {
            let events = record_events(slice);
            if events.contains(&RecordedEvent::LeftUp) && !failed_once {
                failed_once = true;
                send_attempt(&tx, events, true);
                return Err(injected_error());
            }
            send_attempt(&tx, events, false);
            Ok(slice.len() as u32)
        });

        sender.queue_mouse_button(MouseBtn::Left, true).unwrap();
        sender.flush_batch().unwrap();
        let press = recv_attempt(&rx);
        assert_eq!(press.events, vec![RecordedEvent::LeftDown]);
        assert!(!press.failed);

        sender.release_all_stuck_inputs().unwrap();
        let failed_release = recv_attempt(&rx);
        assert_eq!(failed_release.events, vec![RecordedEvent::LeftUp]);
        assert!(failed_release.failed);

        sender.release_all_stuck_inputs().unwrap();
        let retried = recv_attempt(&rx);
        assert_eq!(retried.events, vec![RecordedEvent::LeftUp]);
        assert!(!retried.failed);
    }
    let trailing: Vec<DispatchAttempt> = rx.try_iter().collect();
    assert!(
        trailing
            .iter()
            .all(|a| a.events.as_slice() != [RecordedEvent::LeftUp]),
        "Drop emitted duplicate LeftUp after an explicit successful retry: {trailing:?}"
    );
}

#[test]
fn failed_release_all_is_retried_on_drop() {
    let (tx, rx) = mpsc::channel();
    let mut failed_once = false;
    {
        let mut sender = AsyncWinInputSender::with_dispatcher(move |slice| {
            let events = record_events(slice);
            if events.contains(&RecordedEvent::LeftUp) && !failed_once {
                failed_once = true;
                send_attempt(&tx, events, true);
                return Err(injected_error());
            }
            send_attempt(&tx, events, false);
            Ok(slice.len() as u32)
        });

        sender.queue_mouse_button(MouseBtn::Left, true).unwrap();
        sender.flush_batch().unwrap();
        let press = recv_attempt(&rx);
        assert_eq!(press.events, vec![RecordedEvent::LeftDown]);
        assert!(!press.failed);

        sender.release_all_stuck_inputs().unwrap();
        let failed_release = recv_attempt(&rx);
        assert_eq!(failed_release.events, vec![RecordedEvent::LeftUp]);
        assert!(failed_release.failed);
    }
    let trailing: Vec<DispatchAttempt> = rx.try_iter().collect();
    let left_up_retries: Vec<&DispatchAttempt> = trailing
        .iter()
        .filter(|a| a.events.as_slice() == [RecordedEvent::LeftUp])
        .collect();
    assert_eq!(
        left_up_retries.len(),
        1,
        "expected exactly one LeftUp retry on Drop: {trailing:?}"
    );
    assert!(
        !left_up_retries[0].failed,
        "Drop did not successfully retry the failed stuck-button release: {trailing:?}"
    );
}
