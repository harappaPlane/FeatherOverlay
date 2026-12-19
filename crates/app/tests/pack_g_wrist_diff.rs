use app::wrist_ui::{
    WRIST_CLOCK_RECT, WRIST_TEX_HEIGHT, WRIST_TEX_WIDTH, WristUiRenderer, WristUiSnapshot,
};
use domain::{AppConfig, AppState, DeviceBattery, MonitorLayout, MonitorRect, WristButtonAction};

fn base_snapshot(quick_settings_open: bool) -> WristUiSnapshot {
    let layout = MonitorLayout::from_monitors(&[MonitorRect {
        left: 0,
        top: 0,
        width: 1920,
        height: 1080,
        is_primary: true,
    }]);
    let mut state = AppState::new(AppConfig::default(), layout);
    state.wrist.quick_settings_open = quick_settings_open;
    WristUiSnapshot::from_state(&state, (12, 34, 56))
}

fn diff_region(before: &[u8], after: &[u8], rect: (u32, u32, u32, u32)) -> (usize, usize, usize) {
    let (rx, ry, rw, rh) = rect;
    let mut inside = 0usize;
    let mut outside = 0usize;
    let mut below = 0usize;
    for y in 0..WRIST_TEX_HEIGHT {
        for x in 0..WRIST_TEX_WIDTH {
            let idx = ((y as usize) * WRIST_TEX_WIDTH as usize + x as usize) * 4;
            if before[idx..idx + 4] == after[idx..idx + 4] {
                continue;
            }
            if x >= rx && x < rx + rw && y >= ry && y < ry + rh {
                inside += 1;
            } else {
                outside += 1;
                if y >= ry + rh {
                    below += 1;
                }
            }
        }
    }
    (inside, outside, below)
}

#[test]
fn render_diff_returns_full_on_first_frame_and_clock_rect_on_second_tick() {
    let (cx, cy, cw, ch) = WRIST_CLOCK_RECT;
    assert!(cw > 0 && ch > 0, "clock rect must be non-empty");
    assert!(cx + cw <= WRIST_TEX_WIDTH && cy + ch <= WRIST_TEX_HEIGHT);

    let mut renderer = WristUiRenderer::new();
    let snap1 = base_snapshot(false);
    let (frame, rect) = renderer.render_diff(&snap1);
    assert_eq!(rect, None, "first frame must request a full redraw");
    let mut previous = frame.to_vec();
    assert_eq!(renderer.render_count(), 1);

    // Simulated 90Hz loop across second ticks and an HH:MM rollover.
    let ticks = [(12, 34, 57), (12, 34, 58), (12, 34, 59), (12, 35, 0)];
    for (tick, clock) in ticks.into_iter().enumerate() {
        let mut snap = snap1.clone();
        snap.clock_hms = clock;
        let (frame, rect) = renderer.render_diff(&snap);
        assert_eq!(
            rect,
            Some(WRIST_CLOCK_RECT),
            "clock-only tick {tick} ({clock:?}) must return WRIST_CLOCK_RECT"
        );
        let current = frame.to_vec();
        let (inside, outside, below) = diff_region(&previous, &current, WRIST_CLOCK_RECT);
        assert!(inside > 0, "tick {tick} must change clock pixels");
        assert_eq!(
            outside, 0,
            "tick {tick} must not touch pixels outside clock rect"
        );
        assert_eq!(
            below, 0,
            "tick {tick} must keep battery/button pixels bit-identical"
        );
        previous = current;
    }
    assert_eq!(renderer.render_count(), 5);
}

fn assert_full_redraw(seed: &WristUiSnapshot, changed: &WristUiSnapshot, case: &str) {
    let mut renderer = WristUiRenderer::new();
    let (_, seed_rect) = renderer.render_diff(seed);
    let (_, changed_rect) = renderer.render_diff(changed);
    assert_eq!(seed_rect, None, "{case}: seed must be full");
    assert_eq!(changed_rect, None, "{case}: change must force full redraw");
}

macro_rules! assert_full_change {
    ($base:expr, $case:expr, $field:ident$(.$sub:ident)* = $value:expr) => {{
        let mut changed = $base.clone();
        changed.$field$(.$sub)* = $value;
        assert_full_redraw($base, &changed, $case);
    }};
}

#[test]
fn render_diff_returns_full_when_non_clock_state_changes() {
    let base = base_snapshot(false);
    let toggle = Some(WristButtonAction::ToggleDesktop);
    assert_full_change!(&base, "hovered_btn", hovered_btn = toggle);
    assert_full_change!(&base, "pressed_btn", pressed_btn = toggle);
    assert_full_change!(&base, "desktop_visible", desktop_visible = false);
    assert_full_change!(&base, "keyboard_visible", keyboard_visible = true);
    assert_full_change!(&base, "current_monitor_idx", current_monitor_idx = 1);
    let mut with_fps = base.clone();
    with_fps.config.performance.capture_fps = 60;
    assert_full_redraw(&base, &with_fps, "config.capture_fps");
    assert_full_change!(&base, "quick_settings_open", quick_settings_open = true);

    let mut with_battery = base.clone();
    with_battery.batteries[0] = DeviceBattery {
        present: true,
        level: 0.85,
        is_charging: false,
    };
    assert_full_redraw(&base, &with_battery, "batteries");

    // Quick settings open: a clock tick is still a full redraw, not partial.
    let qs = base_snapshot(true);
    let mut renderer = WristUiRenderer::new();
    assert_eq!(renderer.render_diff(&qs).1, None);
    let mut qs_tick = qs.clone();
    qs_tick.clock_hms = (12, 34, 57);
    assert_eq!(renderer.render_diff(&qs_tick).1, None);

    // State tracking resumes partial clock diffs after a full non-clock redraw.
    let mut renderer = WristUiRenderer::new();
    let s1 = base_snapshot(false);
    assert_eq!(renderer.render_diff(&s1).1, None);
    let mut s2 = s1.clone();
    s2.hovered_btn = Some(WristButtonAction::ToggleDesktop);
    assert_eq!(renderer.render_diff(&s2).1, None);
    let mut s3 = s2;
    s3.clock_hms = (12, 34, 57);
    assert_eq!(renderer.render_diff(&s3).1, Some(WRIST_CLOCK_RECT));
}
