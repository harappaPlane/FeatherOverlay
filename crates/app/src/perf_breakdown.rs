use std::time::Instant;

use domain::AppCommand;

use crate::latency::LatencyTracker;

mod perf_report;

/// Number of top-level tick phases tracked in [`PerfBreakdown`].
pub const PERF_PHASE_COUNT: usize = 7;

/// Tick duration threshold (`2.0 ms`) at or above which a spike diagnostic line is emitted.
pub const SPIKE_THRESHOLD_NS: u64 = 2_000_000;

/// Ordered top-level phases of a single main-loop tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
pub enum PerfPhase {
    Events = 0,
    Battery = 1,
    VrInput = 2,
    Domain = 3,
    Exec = 4,
    Submit = 5,
    Monitors = 6,
}

/// Sub-bucket classification for [`AppCommand`] dispatch timings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExecCmdBucket {
    Laser,
    Ui,
    Attach,
    Haptic,
    Input,
    Other,
}

/// Classifies an [`AppCommand`] into its profiling bucket.
#[must_use]
pub const fn classify_exec_cmd(cmd: &AppCommand) -> ExecCmdBucket {
    match cmd {
        AppCommand::UpdateLaser { .. } => ExecCmdBucket::Laser,
        AppCommand::RedrawKeyboardKey { .. }
        | AppCommand::RedrawKeyboardFull
        | AppCommand::SetKeyboardLayout { .. }
        | AppCommand::RedrawWristUi
        | AppCommand::RedrawWristMedia
        | AppCommand::RedrawWristBattery
        | AppCommand::RedrawWristToast
        | AppCommand::RedrawDesktopBar(_)
        | AppCommand::RedrawSettings => ExecCmdBucket::Ui,
        AppCommand::AttachWindowMonitor { .. } | AppCommand::DetachWindow { .. } => {
            ExecCmdBucket::Attach
        }
        AppCommand::TriggerHaptic { .. } => ExecCmdBucket::Haptic,
        AppCommand::MoveMouseAbs { .. }
        | AppCommand::MouseButton { .. }
        | AppCommand::MouseWheel { .. }
        | AppCommand::KeyScanCode { .. }
        | AppCommand::ReleaseAllInputs => ExecCmdBucket::Input,
        AppCommand::SetOverlayTransform { .. }
        | AppCommand::SetOverlayTransformTrackedDevice { .. }
        | AppCommand::SetOverlayVisible { .. }
        | AppCommand::SetOverlayWidth { .. }
        | AppCommand::SetOverlayAlpha { .. }
        | AppCommand::SetHighPriorityActionSet { .. }
        | AppCommand::SetWindowFps { .. }
        | AppCommand::MediaControl(_)
        | AppCommand::SaveConfigAsync
        | AppCommand::CycleTheme
        | AppCommand::SelectTheme { .. }
        | AppCommand::UnblockNotificationApp { .. }
        | AppCommand::DismissOsNotification { .. } => ExecCmdBucket::Other,
    }
}

/// Sub-phase timings collected during [`CommandExecutor::execute_timed`](crate::CommandExecutor::execute_timed).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ExecTiming {
    pub laser_ns: u64,
    pub ui_ns: u64,
    pub attach_ns: u64,
    pub haptic_ns: u64,
    pub input_ns: u64,
    pub other_ns: u64,
    pub ui_redraws: u8,
}

/// Per-tick phase timings and activity flags recorded when `--perf-log` is enabled.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TickPhaseNanos {
    pub total_ns: u64,
    pub phases_ns: [u64; PERF_PHASE_COUNT],
    pub exec: ExecTiming,
    pub cmd_count: u16,
    pub submitted_windows: u8,
    pub polled_battery: bool,
    pub polled_monitors: bool,
}

/// Returns elapsed time since `start` in nanoseconds, saturating at `u64::MAX`.
#[must_use]
pub fn elapsed_ns(start: Instant) -> u64 {
    start.elapsed().as_nanos().min(u128::from(u64::MAX)) as u64
}

/// Fixed-capacity ring-buffer profiler tracking total, per-phase, and exec sub-bucket latencies.
#[derive(Debug, Clone)]
pub struct PerfBreakdown {
    total: LatencyTracker,
    phases: [LatencyTracker; PERF_PHASE_COUNT],
    exec_laser: LatencyTracker,
    exec_ui: LatencyTracker,
    exec_attach: LatencyTracker,
    exec_haptic: LatencyTracker,
    exec_input: LatencyTracker,
    exec_other: LatencyTracker,
}

impl Default for PerfBreakdown {
    fn default() -> Self {
        Self::new()
    }
}

impl PerfBreakdown {
    /// Creates an empty [`PerfBreakdown`].
    #[must_use]
    pub fn new() -> Self {
        Self {
            total: LatencyTracker::new(),
            phases: std::array::from_fn(|_| LatencyTracker::new()),
            exec_laser: LatencyTracker::new(),
            exec_ui: LatencyTracker::new(),
            exec_attach: LatencyTracker::new(),
            exec_haptic: LatencyTracker::new(),
            exec_input: LatencyTracker::new(),
            exec_other: LatencyTracker::new(),
        }
    }

    /// Allocates a new [`PerfBreakdown`] on the heap once at startup so the ring buffers
    /// stay off the main-loop stack frame.
    #[must_use]
    pub fn new_boxed() -> Box<Self> {
        Box::new(Self::new())
    }

    /// Records a single tick's phase timings with zero heap allocations.
    pub fn record(&mut self, sample: &TickPhaseNanos) {
        self.total.record_nanos(sample.total_ns);
        for (tracker, &ns) in self.phases.iter_mut().zip(&sample.phases_ns) {
            tracker.record_nanos(ns);
        }
        self.exec_laser.record_nanos(sample.exec.laser_ns);
        self.exec_ui.record_nanos(sample.exec.ui_ns);
        self.exec_attach.record_nanos(sample.exec.attach_ns);
        self.exec_haptic.record_nanos(sample.exec.haptic_ns);
        self.exec_input.record_nanos(sample.exec.input_ns);
        self.exec_other.record_nanos(sample.exec.other_ns);
    }
}
