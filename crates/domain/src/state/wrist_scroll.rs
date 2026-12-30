use super::AppState;

const SCROLL_RATE_PER_SEC: f32 = 3.5;
const MAX_ACCUM: f32 = 16.0;

/// Accumulates vertical stick input and returns integer row deltas
/// (positive = scroll down toward larger rows, negative = scroll up toward row 0).
pub(super) fn step_scroll_accum(stick_y: f32, dt_secs: f32, deadzone: f32, accum: &mut f32) -> i32 {
    let dz = if deadzone.is_finite() {
        deadzone.max(0.0)
    } else {
        0.0
    };
    if !stick_y.is_finite() || !dt_secs.is_finite() || dt_secs <= 0.0 || stick_y.abs() <= dz {
        *accum = 0.0;
        return 0;
    }
    let raw = *accum + stick_y * dt_secs * SCROLL_RATE_PER_SEC;
    if !raw.is_finite() {
        *accum = 0.0;
        return 0;
    }
    let next = raw.clamp(-MAX_ACCUM, MAX_ACCUM);
    let steps = next.trunc() as i32;
    if steps == 0 {
        *accum = next;
        return 0;
    }
    let rem = next - steps as f32;
    *accum = if rem.is_finite() { rem } else { 0.0 };
    -steps
}

pub(super) fn apply_battery_scroll(state: &mut AppState, stick_y: f32, dt_secs: f32) {
    let dz = state.config.input.stick_deadzone;
    let delta = step_scroll_accum(stick_y, dt_secs, dz, &mut state.wrist.battery_scroll_accum);
    if delta == 0 {
        return;
    }
    let prev = state.wrist.battery_scroll_row;
    let max = state.wrist.battery_max_scroll_row();
    let next = if delta < 0 {
        prev.saturating_sub(delta.unsigned_abs() as usize)
    } else {
        prev.saturating_add(delta as usize).min(max)
    };
    if next != prev {
        state.wrist.battery_scroll_row = next;
        state.wrist.battery_dirty = true;
    }
}

pub(super) fn apply_toast_scroll(state: &mut AppState, stick_y: f32, dt_secs: f32) -> bool {
    let dz = state.config.input.stick_deadzone;
    let delta = step_scroll_accum(stick_y, dt_secs, dz, &mut state.wrist.toast_scroll_accum);
    if delta == 0 {
        return false;
    }
    let changed = state.wrist.toast_list.scroll_by(delta);
    if changed {
        state.wrist.toast_dirty = true;
    }
    changed
}
