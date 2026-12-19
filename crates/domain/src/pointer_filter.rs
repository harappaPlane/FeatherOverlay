use glam::Vec3;

const TELEPORT_DISTANCE: f32 = 0.15;
const TELEPORT_DOT: f32 = 0.85;
const D_CUTOFF_HZ: f32 = 1.0;
const MIN_CUTOFF_BASE_HZ: f32 = 1.0;
const MIN_CUTOFF_SPAN_HZ: f32 = 14.0;
const BETA_SPAN: f32 = 30.0;
const BETA_BASE: f32 = 5.0;

/// Adaptive One-Euro filter state for a controller's laser ray origin and direction.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct PointerFilter {
    initialized: bool,
    origin: Vec3,
    dir: Vec3,
    d_origin: Vec3,
    d_dir: Vec3,
}

impl PointerFilter {
    /// Clears initialized state and returns the filter to its default idle state.
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Filters `(origin, dir)` with an adaptive One-Euro cutoff.
    pub fn filter(
        &mut self,
        origin: Vec3,
        dir: Vec3,
        dt_secs: f32,
        smoothing: f32,
    ) -> (Vec3, Vec3) {
        if !origin.is_finite()
            || !dir.is_finite()
            || !smoothing.is_finite()
            || smoothing <= 0.0
            || !dt_secs.is_finite()
            || dt_secs <= 0.0
        {
            if origin.is_finite() && dir.is_finite() {
                self.snap(origin, dir);
            }
            return (origin, dir);
        }

        if !self.initialized
            || (origin - self.origin).length_squared() > TELEPORT_DISTANCE * TELEPORT_DISTANCE
            || dir.dot(self.dir) < TELEPORT_DOT
        {
            self.snap(origin, dir);
            return (origin, dir);
        }

        let s = smoothing.clamp(0.0, 0.95);
        let min_cutoff = MIN_CUTOFF_BASE_HZ + (1.0 - s) * MIN_CUTOFF_SPAN_HZ;
        let beta = (1.0 - s) * BETA_SPAN + BETA_BASE;
        let alpha_d = alpha(dt_secs, D_CUTOFF_HZ);

        let raw_d_origin = (origin - self.origin) / dt_secs;
        if !raw_d_origin.is_finite() {
            self.snap(origin, dir);
            return (origin, dir);
        }
        self.d_origin = self.d_origin.lerp(raw_d_origin, alpha_d);
        let cutoff_origin = min_cutoff + beta * self.d_origin.length();
        let alpha_origin = alpha(dt_secs, cutoff_origin);
        let next_origin = self.origin.lerp(origin, alpha_origin);

        let raw_d_dir = (dir - self.dir) / dt_secs;
        if !raw_d_dir.is_finite() {
            self.snap(origin, dir);
            return (origin, dir);
        }
        self.d_dir = self.d_dir.lerp(raw_d_dir, alpha_d);
        let cutoff_dir = min_cutoff + beta * self.d_dir.length();
        let alpha_dir = alpha(dt_secs, cutoff_dir);
        let next_dir_raw = self.dir.lerp(dir, alpha_dir);
        let normalized = next_dir_raw.normalize_or_zero();
        let next_dir = if normalized.length_squared() > 0.5 {
            normalized
        } else {
            dir
        };

        if !next_origin.is_finite() || !next_dir.is_finite() {
            self.snap(origin, dir);
            return (origin, dir);
        }
        self.origin = next_origin;
        self.dir = next_dir;
        (next_origin, next_dir)
    }

    fn snap(&mut self, origin: Vec3, dir: Vec3) {
        self.initialized = true;
        self.origin = origin;
        self.dir = dir;
        self.d_origin = Vec3::ZERO;
        self.d_dir = Vec3::ZERO;
    }
}

fn alpha(dt_secs: f32, cutoff_hz: f32) -> f32 {
    if !cutoff_hz.is_finite() || cutoff_hz <= 0.0 {
        return 1.0;
    }
    1.0 / (1.0 + 1.0 / (2.0 * std::f32::consts::PI * cutoff_hz * dt_secs))
}
