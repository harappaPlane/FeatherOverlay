use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use domain::MouseBtn;
use platform_win::AsyncWinInputSender;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT_MOUSE, MOUSEEVENTF_ABSOLUTE, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MOVE,
    MOUSEEVENTF_VIRTUALDESK,
};

#[derive(Debug, Clone, PartialEq, Eq)]
enum RecordedEvent {
    Move(i32, i32),
    LeftDown,
    LeftUp,
    Other,
}

fn record_events(
    slice: &[windows::Win32::UI::Input::KeyboardAndMouse::INPUT],
) -> Vec<RecordedEvent> {
    let move_flags = MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK;
    slice
        .iter()
        .map(|inp| {
            if inp.r#type == INPUT_MOUSE {
                let mi = unsafe { inp.Anonymous.mi };
                if mi.dwFlags == move_flags {
                    return RecordedEvent::Move(mi.dx, mi.dy);
                }
                if mi.dwFlags == MOUSEEVENTF_LEFTDOWN {
                    return RecordedEvent::LeftDown;
                }
                if mi.dwFlags == MOUSEEVENTF_LEFTUP {
                    return RecordedEvent::LeftUp;
                }
            }
            RecordedEvent::Other
        })
        .collect()
}

#[test]
fn atomic_batch_delivers_move_and_button_together() {
    let batches: Arc<Mutex<Vec<Vec<RecordedEvent>>>> = Arc::new(Mutex::new(Vec::new()));
    let captured = Arc::clone(&batches);
    {
        let mut sender = AsyncWinInputSender::with_dispatcher(move |slice| {
            captured.lock().unwrap().push(record_events(slice));
            Ok(slice.len() as u32)
        });
        sender.queue_mouse_move(1000, 2000).unwrap();
        sender.queue_mouse_button(MouseBtn::Left, true).unwrap();
        sender.flush_batch().unwrap();
    }
    let log = batches.lock().unwrap();
    assert_eq!(
        log[0],
        vec![RecordedEvent::Move(1000, 2000), RecordedEvent::LeftDown]
    );
    assert!(
        log.iter()
            .skip(1)
            .flatten()
            .any(|e| *e == RecordedEvent::LeftUp)
    );
}

#[test]
fn move_only_batches_coalesce_while_worker_is_blocked() {
    let batches: Arc<Mutex<Vec<Vec<RecordedEvent>>>> = Arc::new(Mutex::new(Vec::new()));
    let captured = Arc::clone(&batches);
    let started = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let started_worker = Arc::clone(&started);
    let t0 = Instant::now();
    {
        let mut sender = AsyncWinInputSender::with_dispatcher(move |slice| {
            let mut log = captured.lock().unwrap();
            let first = log.is_empty();
            log.push(record_events(slice));
            drop(log);
            if first {
                started_worker.store(true, std::sync::atomic::Ordering::Release);
                thread::sleep(Duration::from_millis(60));
            }
            Ok(slice.len() as u32)
        });
        sender.queue_mouse_move(1, 1).unwrap();
        sender.flush_batch().unwrap();
        while !started.load(std::sync::atomic::Ordering::Acquire) {
            thread::yield_now();
        }
        for i in 2..=11 {
            sender.queue_mouse_move(i * 100, i * 200).unwrap();
            sender.flush_batch().unwrap();
        }
        let enqueue_elapsed = t0.elapsed();
        assert!(
            enqueue_elapsed < Duration::from_millis(45),
            "main thread blocked for {enqueue_elapsed:?}"
        );
    }
    let log = batches.lock().unwrap();
    assert!(
        log.len() < 11,
        "expected coalescing, got {} calls",
        log.len()
    );
    assert_eq!(log.last().unwrap(), &vec![RecordedEvent::Move(1100, 2200)]);
}

#[test]
fn strict_ordering_around_click_and_release_all() {
    let batches: Arc<Mutex<Vec<Vec<RecordedEvent>>>> = Arc::new(Mutex::new(Vec::new()));
    let captured = Arc::clone(&batches);
    {
        let mut sender = AsyncWinInputSender::with_dispatcher(move |slice| {
            captured.lock().unwrap().push(record_events(slice));
            Ok(slice.len() as u32)
        });
        sender.queue_mouse_move(10, 10).unwrap();
        sender.flush_batch().unwrap();
        sender.queue_mouse_button(MouseBtn::Left, true).unwrap();
        sender.flush_batch().unwrap();
        sender.queue_mouse_move(20, 20).unwrap();
        sender.flush_batch().unwrap();
        sender.queue_mouse_move(30, 30).unwrap();
        sender.flush_batch().unwrap();
        sender.release_all_stuck_inputs().unwrap();
    }
    let flat: Vec<RecordedEvent> = batches.lock().unwrap().iter().flatten().cloned().collect();
    let click_pos = flat
        .iter()
        .position(|e| *e == RecordedEvent::LeftDown)
        .unwrap();
    let last_move_pos = flat
        .iter()
        .position(|e| *e == RecordedEvent::Move(30, 30))
        .unwrap();
    let release_pos = flat
        .iter()
        .position(|e| *e == RecordedEvent::LeftUp)
        .unwrap();
    assert!(click_pos < last_move_pos);
    assert!(last_move_pos < release_pos);
}

#[test]
fn drop_drains_pending_batch_and_releases_stuck_button() {
    let batches: Arc<Mutex<Vec<Vec<RecordedEvent>>>> = Arc::new(Mutex::new(Vec::new()));
    let captured = Arc::clone(&batches);
    {
        let mut sender = AsyncWinInputSender::with_dispatcher(move |slice| {
            captured.lock().unwrap().push(record_events(slice));
            Ok(slice.len() as u32)
        });
        sender.queue_mouse_button(MouseBtn::Left, true).unwrap();
        sender.flush_batch().unwrap();
    }
    let flat: Vec<RecordedEvent> = batches.lock().unwrap().iter().flatten().cloned().collect();
    assert_eq!(flat, vec![RecordedEvent::LeftDown, RecordedEvent::LeftUp]);
}
