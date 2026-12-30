use std::sync::mpsc;
use std::time::Duration;

use platform_win::PlatformError;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_MOUSE, MOUSEEVENTF_ABSOLUTE, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP,
    MOUSEEVENTF_MOVE, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, MOUSEEVENTF_VIRTUALDESK,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordedEvent {
    Move(i32, i32),
    LeftDown,
    LeftUp,
    RightDown,
    RightUp,
    Other,
}

#[derive(Debug)]
pub struct DispatchAttempt {
    pub events: Vec<RecordedEvent>,
    pub failed: bool,
}

pub fn record_events(slice: &[INPUT]) -> Vec<RecordedEvent> {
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
                if mi.dwFlags == MOUSEEVENTF_RIGHTDOWN {
                    return RecordedEvent::RightDown;
                }
                if mi.dwFlags == MOUSEEVENTF_RIGHTUP {
                    return RecordedEvent::RightUp;
                }
            }
            RecordedEvent::Other
        })
        .collect()
}

pub fn injected_error() -> PlatformError {
    PlatformError::InvalidArgument("injected dispatcher failure")
}

pub fn send_attempt(tx: &mpsc::Sender<DispatchAttempt>, events: Vec<RecordedEvent>, failed: bool) {
    tx.send(DispatchAttempt { events, failed })
        .expect("test attempt receiver should stay alive");
}

pub fn recv_attempt(rx: &mpsc::Receiver<DispatchAttempt>) -> DispatchAttempt {
    rx.recv_timeout(Duration::from_secs(5))
        .expect("worker did not dispatch within 5 seconds")
}
