/// Backoff applied between consecutive deferred UI texture rebuild failures.
pub const UI_REBUILD_BACKOFF_MS: u64 = 250;

/// Tracks consecutive `rebuild_ui_textures` failures and gates retry attempts.
#[derive(Debug, Default, Clone, Copy)]
pub struct UiRebuildBackoff {
    next_retry_ms: u64,
    failure_streak: u64,
}

impl UiRebuildBackoff {
    /// Creates a fresh state that permits the first attempt immediately.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            next_retry_ms: 0,
            failure_streak: 0,
        }
    }

    /// Returns `true` when `now_ms` has reached the next permitted retry time.
    #[must_use]
    pub const fn should_attempt(&self, now_ms: u64) -> bool {
        now_ms >= self.next_retry_ms
    }

    /// Records a failed attempt and returns `true` when the failure should be logged.
    pub fn record_failure(&mut self, now_ms: u64) -> bool {
        self.failure_streak = self.failure_streak.saturating_add(1);
        self.next_retry_ms = now_ms.saturating_add(UI_REBUILD_BACKOFF_MS);
        self.failure_streak == 1 || self.failure_streak.is_multiple_of(8)
    }

    /// Clears the failure streak and backoff after success or device recovery.
    pub fn reset(&mut self) {
        self.next_retry_ms = 0;
        self.failure_streak = 0;
    }

    /// Returns the current consecutive failure count.
    #[must_use]
    pub const fn failure_streak(&self) -> u64 {
        self.failure_streak
    }
}
