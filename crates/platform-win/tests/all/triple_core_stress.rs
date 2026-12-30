use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use platform_win::TripleBufferCore;

const WORDS: usize = 8;

/// Three slots with a multi-word payload (torn reads/writes are detectable) and
/// a per-slot "users" counter proving producer/consumer never touch the same slot.
struct Shared {
    core: TripleBufferCore,
    payload: [[AtomicU64; WORDS]; 3],
    users: [AtomicI32; 3],
    violations: AtomicU64,
    producer_done: AtomicBool,
}

impl Shared {
    fn new() -> Self {
        Self {
            core: TripleBufferCore::new(),
            payload: std::array::from_fn(|_| std::array::from_fn(|_| AtomicU64::new(0))),
            users: std::array::from_fn(|_| AtomicI32::new(0)),
            violations: AtomicU64::new(0),
            producer_done: AtomicBool::new(false),
        }
    }

    fn enter(&self, slot: usize) {
        if self.users[slot].fetch_add(1, Ordering::SeqCst) != 0 {
            self.violations.fetch_add(1, Ordering::SeqCst);
        }
    }

    fn leave(&self, slot: usize) {
        self.users[slot].fetch_sub(1, Ordering::SeqCst);
    }
}

fn producer(s: Arc<Shared>, frames: u64, yield_every: u64) {
    for seq in 1..=frames {
        let w = s.core.write_index();
        s.enter(w);
        for word in &s.payload[w] {
            word.store(seq, Ordering::Relaxed);
        }
        s.leave(w);
        assert_eq!(s.core.commit_write(), w);
        if yield_every != 0 && seq % yield_every == 0 {
            thread::yield_now();
        }
    }
    s.producer_done.store(true, Ordering::Release);
}

/// Returns `(frames_seen, last_seq)`.
fn consumer(s: Arc<Shared>, frames: u64, sleep_every: u64) -> (u64, u64) {
    let deadline = Instant::now() + Duration::from_secs(60);
    let (mut last, mut seen, mut held): (u64, u64, Option<usize>) = (0, 0, None);
    while last < frames {
        assert!(
            Instant::now() < deadline,
            "consumer timed out at seq {last}"
        );
        let done = s.producer_done.load(Ordering::Acquire);
        // Release the currently displayed slot before handing it back to the core.
        if let Some(d) = held.take() {
            s.leave(d);
        }
        match s.core.acquire_display() {
            Some(d) => {
                s.enter(d);
                held = Some(d);
                let first = s.payload[d][0].load(Ordering::Relaxed);
                for word in &s.payload[d] {
                    assert_eq!(
                        word.load(Ordering::Relaxed),
                        first,
                        "torn frame in slot {d}"
                    );
                }
                assert!(first > last, "non-monotonic frame {first} after {last}");
                last = first;
                seen += 1;
                if sleep_every != 0 && seen % sleep_every == 0 {
                    thread::sleep(Duration::from_micros(50));
                }
            }
            None if done => break,
            None => thread::yield_now(),
        }
    }
    if let Some(d) = held.take() {
        s.leave(d);
    }
    (seen, last)
}

fn run(frames: u64, yield_every: u64, sleep_every: u64) {
    let s = Arc::new(Shared::new());
    let p = {
        let s = Arc::clone(&s);
        thread::spawn(move || producer(s, frames, yield_every))
    };
    let c = {
        let s = Arc::clone(&s);
        thread::spawn(move || consumer(s, frames, sleep_every))
    };
    p.join().expect("producer panicked");
    let (seen, last) = c.join().expect("consumer panicked");

    assert_eq!(
        s.violations.load(Ordering::SeqCst),
        0,
        "slot exclusivity violated"
    );
    assert_eq!(
        last, frames,
        "consumer must eventually observe the final frame"
    );
    assert!(seen >= 1 && seen <= frames);
    assert!(s.core.is_consistent());
    assert!(!s.core.is_dirty());
    assert!(s.users.iter().all(|u| u.load(Ordering::SeqCst) == 0));
}

#[test]
fn stress_full_speed_100k_frames() {
    run(100_000, 0, 0);
}

#[test]
fn stress_slow_consumer_overwrites_frames_without_tearing() {
    run(50_000, 0, 64);
}

#[test]
fn stress_cooperative_scheduling_50k_frames() {
    run(50_000, 3, 0);
}
