use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, mpsc};
use std::time::Duration;

use platform_win::{AsyncWinInputSender, SessionStarter};

const SYNC_TIMEOUT: Duration = Duration::from_secs(5);

fn await_panic_entry(rx: &mpsc::Receiver<()>, label: &str) {
    rx.recv_timeout(SYNC_TIMEOUT)
        .unwrap_or_else(|_| panic!("{label} did not enter panicking worker within timeout"));
}

#[test]
fn dropping_input_sender_after_worker_panic_does_not_panic() {
    let (entered_tx, entered_rx) = mpsc::channel();
    let mut sender = AsyncWinInputSender::with_dispatcher(move |_slice| {
        entered_tx
            .send(())
            .expect("main thread should keep panic signal receiver");
        panic!("injected dispatcher panic");
    });
    sender.queue_mouse_move(10, 20).unwrap();
    sender.flush_batch().unwrap();
    await_panic_entry(&entered_rx, "AsyncWinInputSender");

    let drop_result = catch_unwind(AssertUnwindSafe(|| drop(sender)));
    assert!(drop_result.is_ok(), "AsyncWinInputSender::drop panicked");
}

#[test]
fn dropping_session_starter_after_worker_panic_does_not_panic() {
    let (entered_tx, entered_rx) = mpsc::channel();
    let starter = SessionStarter::new();
    let closed = Arc::new(AtomicBool::new(false));
    let session = starter.spawn_session::<(), _>(closed, move |_cancelled| {
        entered_tx
            .send(())
            .expect("main thread should keep panic signal receiver");
        panic!("injected session builder panic");
    });
    await_panic_entry(&entered_rx, "SessionStarter");
    assert!(!session.is_ready());

    let drop_result = catch_unwind(AssertUnwindSafe(|| drop(starter)));
    assert!(drop_result.is_ok(), "SessionStarter::drop panicked");
    drop(session);
}
