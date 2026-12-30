use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::thread;
use std::time::Duration;

use domain::MouseBtn;
use platform_win::{ASYNC_INPUT_QUEUE_CAP, AsyncWinInputSender, HubSession, SessionStarter};

const SYNC_TIMEOUT: Duration = Duration::from_secs(5);

struct UnwindSignal(mpsc::Sender<()>);

impl Drop for UnwindSignal {
    fn drop(&mut self) {
        let _ = self.0.send(());
    }
}

fn run_with_timeout<T, F>(label: &str, scenario: F) -> T
where
    T: Send + 'static,
    F: FnOnce() -> T + Send + 'static,
{
    let (done_tx, done_rx) = mpsc::channel();
    thread::spawn(move || {
        let result = scenario();
        let _ = done_tx.send(result);
    });
    done_rx
        .recv_timeout(SYNC_TIMEOUT)
        .unwrap_or_else(|_| panic!("{label} did not complete within timeout (deadlock?)"))
}

struct SenderReport {
    release_ok: bool,
    drop_ok: bool,
}

#[test]
fn input_sender_worker_panic_does_not_block_producer_after_queue_fills() {
    let report = run_with_timeout("AsyncWinInputSender panic liveness", || {
        let (entered_tx, entered_rx) = mpsc::channel();
        let (unwind_tx, unwind_rx) = mpsc::channel();
        let mut sender = AsyncWinInputSender::with_dispatcher(move |_slice| {
            let _guard = UnwindSignal(unwind_tx.clone());
            entered_tx
                .send(())
                .expect("main scenario should keep panic signal receiver");
            panic!("injected dispatcher panic");
        });
        sender.queue_mouse_move(10, 20).unwrap();
        sender.flush_batch().unwrap();
        entered_rx
            .recv_timeout(SYNC_TIMEOUT)
            .expect("worker did not enter panicking dispatcher");
        unwind_rx
            .recv_timeout(SYNC_TIMEOUT)
            .expect("worker panic did not unwind");

        for i in 0..(ASYNC_INPUT_QUEUE_CAP + 4) {
            sender
                .queue_mouse_button(MouseBtn::Left, i % 2 == 0)
                .expect("queue_mouse_button should accept events after worker panic");
            sender
                .flush_batch()
                .expect("flush_batch should complete promptly after worker panic");
        }
        let release_ok = sender.release_all_stuck_inputs().is_ok();
        let drop_ok = catch_unwind(AssertUnwindSafe(|| drop(sender))).is_ok();
        SenderReport {
            release_ok,
            drop_ok,
        }
    });

    assert!(
        report.release_ok,
        "release_all_stuck_inputs returned an error after worker panic"
    );
    assert!(
        report.drop_ok,
        "AsyncWinInputSender::drop panicked after worker panic"
    );
}

struct SessionReport {
    first_ready: bool,
    first_failed: bool,
    second_ready: bool,
    second_failed: bool,
    second_ran: bool,
    third_ready: bool,
    third_failed: bool,
    third_ran: bool,
    drop_ok: bool,
}

#[test]
fn session_starter_worker_panic_unblocks_drain_and_marks_sessions_failed() {
    let report = run_with_timeout("SessionStarter panic liveness", || {
        let starter = SessionStarter::new();
        let (entered_tx, entered_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel::<()>();
        let (unwind_tx, unwind_rx) = mpsc::channel();

        let first =
            starter.spawn_session::<(), _>(Arc::new(AtomicBool::new(false)), move |_cancelled| {
                let _guard = UnwindSignal(unwind_tx);
                entered_tx
                    .send(())
                    .expect("main scenario should keep entry signal receiver");
                release_rx
                    .recv()
                    .expect("main scenario should keep panic gate sender");
                panic!("injected session builder panic");
            });
        entered_rx
            .recv_timeout(SYNC_TIMEOUT)
            .expect("first builder did not start");

        let second_ran = Arc::new(AtomicBool::new(false));
        let second_ran_w = Arc::clone(&second_ran);
        let second =
            starter.spawn_session::<(), _>(Arc::new(AtomicBool::new(false)), move |_cancelled| {
                second_ran_w.store(true, Ordering::Release);
                Ok(())
            });
        release_tx.send(()).expect("release panic gate");
        unwind_rx
            .recv_timeout(SYNC_TIMEOUT)
            .expect("first builder panic did not unwind");

        starter.drain_pending();

        let third_ran = Arc::new(AtomicBool::new(false));
        let third_ran_w = Arc::clone(&third_ran);
        let third =
            starter.spawn_session::<(), _>(Arc::new(AtomicBool::new(false)), move |_cancelled| {
                third_ran_w.store(true, Ordering::Release);
                Ok(())
            });

        let first_ready = first.is_ready();
        let first_failed = first.is_start_failed();
        let second_ready = second.is_ready();
        let second_failed = second.is_start_failed();
        let third_ready = third.is_ready();
        let third_failed = third.is_start_failed();
        let drop_ok = catch_unwind(AssertUnwindSafe(|| drop(starter))).is_ok();
        SessionReport {
            first_ready,
            first_failed,
            second_ready,
            second_failed,
            second_ran: second_ran.load(Ordering::Acquire),
            third_ready,
            third_failed,
            third_ran: third_ran.load(Ordering::Acquire),
            drop_ok,
        }
    });

    assert!(!report.first_ready, "panicked session must not be ready");
    assert!(
        report.first_failed,
        "panicked session must be marked start-failed"
    );
    assert!(
        !report.second_ready,
        "queued session must not become ready after worker panic"
    );
    assert!(
        report.second_failed,
        "queued session behind panicking builder must be marked failed"
    );
    assert!(
        !report.second_ran,
        "queued session builder must not run after worker panic"
    );
    assert!(
        !report.third_ready,
        "session spawned after worker panic must not be ready"
    );
    assert!(
        report.third_failed,
        "session spawned after worker panic must immediately be marked failed"
    );
    assert!(
        !report.third_ran,
        "builder spawned after worker panic must never run"
    );
    assert!(
        report.drop_ok,
        "SessionStarter::drop panicked after worker panic"
    );
}
