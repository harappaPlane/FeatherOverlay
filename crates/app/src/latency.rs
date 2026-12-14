use std::time::Duration;

/// Fixed capacity of the zero-allocation tick latency ring buffer.
pub const LATENCY_RING_CAPACITY: usize = 1024;

/// Summary percentiles computed from [`LatencyTracker`] in microseconds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LatencySummary {
    pub sample_count: usize,
    pub p50_us: f64,
    pub p95_us: f64,
    pub p99_us: f64,
    pub max_us: f64,
}

/// Fixed-size 1,024-sample ring buffer for tracking per-tick processing time
/// with zero heap allocations on the hot path.
#[derive(Debug, Clone)]
pub struct LatencyTracker {
    samples_ns: [u64; LATENCY_RING_CAPACITY],
    write_idx: usize,
    len: usize,
    total_recorded: u64,
}

impl Default for LatencyTracker {
    fn default() -> Self {
        Self::new()
    }
}

impl LatencyTracker {
    /// Creates an empty [`LatencyTracker`].
    #[must_use]
    pub const fn new() -> Self {
        Self {
            samples_ns: [0; LATENCY_RING_CAPACITY],
            write_idx: 0,
            len: 0,
            total_recorded: 0,
        }
    }

    /// Records a single tick duration (zero heap allocations).
    pub fn record(&mut self, elapsed: Duration) {
        let nanos = elapsed.as_nanos().min(u128::from(u64::MAX)) as u64;
        self.record_nanos(nanos);
    }

    /// Records a single tick duration in nanoseconds (zero heap allocations).
    pub fn record_nanos(&mut self, nanos: u64) {
        self.samples_ns[self.write_idx] = nanos;
        self.write_idx = (self.write_idx + 1) % LATENCY_RING_CAPACITY;
        if self.len < LATENCY_RING_CAPACITY {
            self.len += 1;
        }
        self.total_recorded = self.total_recorded.saturating_add(1);
    }

    /// Returns the number of samples currently stored (`0..=1024`).
    #[must_use]
    pub const fn len(&self) -> usize {
        self.len
    }

    /// Returns `true` if no samples have been recorded yet.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Returns the total number of ticks recorded since creation or reset.
    #[must_use]
    pub const fn total_recorded(&self) -> u64 {
        self.total_recorded
    }

    /// Clears all recorded samples.
    pub fn reset(&mut self) {
        self.write_idx = 0;
        self.len = 0;
        self.total_recorded = 0;
    }

    /// Computes P50, P95, P99, and max latency (in microseconds) without heap allocation.
    #[must_use]
    pub fn summary(&self) -> Option<LatencySummary> {
        if self.len == 0 {
            return None;
        }
        let mut sorted = [0u64; LATENCY_RING_CAPACITY];
        let slice = &mut sorted[..self.len];
        slice.copy_from_slice(&self.samples_ns[..self.len]);
        slice.sort_unstable();

        let p50 = percentile_value(slice, 50);
        let p95 = percentile_value(slice, 95);
        let p99 = percentile_value(slice, 99);
        let max = slice[self.len - 1];

        Some(LatencySummary {
            sample_count: self.len,
            p50_us: p50 as f64 / 1000.0,
            p95_us: p95 as f64 / 1000.0,
            p99_us: p99 as f64 / 1000.0,
            max_us: max as f64 / 1000.0,
        })
    }
}

/// Nearest-rank percentile on a non-empty sorted slice (`pct` in `1..=100`).
fn percentile_value(sorted: &[u64], pct: usize) -> u64 {
    let n = sorted.len();
    let rank = (n * pct).div_ceil(100);
    let idx = rank.saturating_sub(1).min(n - 1);
    sorted[idx]
}
