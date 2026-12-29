use std::fmt::Write as _;

use crate::latency::LatencyTracker;

use super::{PerfBreakdown, PerfPhase, SPIKE_THRESHOLD_NS, TickPhaseNanos};

impl PerfBreakdown {
    /// Formats a multi-line percentile breakdown report, or `None` when empty.
    #[must_use]
    pub fn format_report(&self) -> Option<String> {
        let total = self.total.summary()?;
        let mut out = String::with_capacity(640);
        let _ = writeln!(
            out,
            "[perf] tick latency (n={}): P50={:.1}us P95={:.1}us P99={:.1}us max={:.1}us",
            total.sample_count, total.p50_us, total.p95_us, total.p99_us, total.max_us
        );
        let rows: [(&str, &LatencyTracker); 13] = [
            ("events", &self.phases[PerfPhase::Events as usize]),
            ("battery", &self.phases[PerfPhase::Battery as usize]),
            ("vr_input", &self.phases[PerfPhase::VrInput as usize]),
            ("domain", &self.phases[PerfPhase::Domain as usize]),
            ("exec", &self.phases[PerfPhase::Exec as usize]),
            ("  laser", &self.exec_laser),
            ("  ui", &self.exec_ui),
            ("  attach", &self.exec_attach),
            ("  haptic", &self.exec_haptic),
            ("  input", &self.exec_input),
            ("  other", &self.exec_other),
            ("submit", &self.phases[PerfPhase::Submit as usize]),
            ("monitors", &self.phases[PerfPhase::Monitors as usize]),
        ];
        for (label, tracker) in rows {
            if let Some(s) = tracker.summary() {
                let _ = writeln!(
                    out,
                    "[perf]   {label:<10} P50={:>7.1}us P95={:>7.1}us P99={:>7.1}us max={:>8.1}us",
                    s.p50_us, s.p95_us, s.p99_us, s.max_us
                );
            }
        }
        Some(out)
    }

    /// Formats a single-line diagnostic when `sample.total_ns >= SPIKE_THRESHOLD_NS`.
    #[must_use]
    pub fn format_spike(frame_index: u64, sample: &TickPhaseNanos) -> Option<String> {
        if sample.total_ns < SPIKE_THRESHOLD_NS {
            return None;
        }
        let ms = |ns: u64| ns as f64 / 1_000_000.0;
        let p = &sample.phases_ns;
        let e = &sample.exec;
        Some(format!(
            "[perf][spike] frame={frame_index} total={:.2}ms | events={:.2} battery={:.2} vr_input={:.2} domain={:.2} exec={:.2}(laser={:.2} ui={:.2} attach={:.2} haptic={:.2} input={:.2} other={:.2} cmds={} ui_n={}) submit={:.2}(wins={}) monitors={:.2}(mon={} bat={})",
            ms(sample.total_ns),
            ms(p[PerfPhase::Events as usize]),
            ms(p[PerfPhase::Battery as usize]),
            ms(p[PerfPhase::VrInput as usize]),
            ms(p[PerfPhase::Domain as usize]),
            ms(p[PerfPhase::Exec as usize]),
            ms(e.laser_ns),
            ms(e.ui_ns),
            ms(e.attach_ns),
            ms(e.haptic_ns),
            ms(e.input_ns),
            ms(e.other_ns),
            sample.cmd_count,
            e.ui_redraws,
            ms(p[PerfPhase::Submit as usize]),
            sample.submitted_windows,
            ms(p[PerfPhase::Monitors as usize]),
            u8::from(sample.polled_monitors),
            u8::from(sample.polled_battery),
        ))
    }
}
