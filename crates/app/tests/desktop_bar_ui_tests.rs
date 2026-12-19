#[path = "common/desktop_bar_support.rs"]
mod support;

use app::{DesktopBarRenderer, DesktopBarSnapshot};
use domain::DesktopBarAction::{SelectMonitor, ToggleLock, ToggleMonitorPicker};
use domain::{LOCK_BUTTON_RECT, MONITOR_BUTTON_RECT};
use support::{
    TEX_BYTES, region_alpha_nonzero, region_diff, render_with, row_region, snapshot,
    state_with_monitors, uv_region,
};

#[test]
fn from_state_mirrors_desktop_bar_and_monitor_fields() {
    let mut state = state_with_monitors(2);
    state.desktop_bar.locked = true;
    state.desktop_bar.picker_open = true;
    state.desktop_bar.hovered = Some(ToggleLock);
    state.desktop_bar.pressed = Some(SelectMonitor(1));
    state.current_monitor_idx = 1;
    let snap = DesktopBarSnapshot::from_state(&state);
    assert!(snap.locked && snap.picker_open);
    assert_eq!(snap.hovered, Some(ToggleLock));
    assert_eq!(snap.pressed, Some(SelectMonitor(1)));
    assert_eq!(snap.current_monitor_idx, 1);
    assert_eq!(snap.monitor_count, 2);
    assert_eq!(&snap.monitor_sizes[..2], &[(1920, 1080), (2560, 1440)]);
    assert!(snap.monitor_sizes[2..].iter().all(|&size| size == (0, 0)));
}

#[test]
fn default_unlocked_render_produces_valid_bgra8_buffer_and_increments_count() {
    let mut renderer = DesktopBarRenderer::new();
    assert_eq!(renderer.dimensions(), (384, 256));
    assert_eq!(renderer.render_count(), 0);
    assert_eq!(renderer.bgra_bytes().len(), 384 * 256 * 4);

    let first = renderer.render(&snapshot(false, false, 2)).to_vec();
    assert_eq!(first.len(), 384 * 256 * 4);
    assert_eq!(renderer.render_count(), 1);
    assert!(first.iter().any(|&b| b != 0));

    let second = renderer.render(&snapshot(false, false, 2)).to_vec();
    assert_eq!(renderer.render_count(), 2);
    assert_eq!(first, second);
}

#[test]
fn locked_and_unlocked_render_distinct_lock_icon_pixels() {
    let mut renderer = DesktopBarRenderer::new();
    let unlocked = renderer.render(&snapshot(false, false, 2)).to_vec();
    let locked = renderer.render(&snapshot(true, false, 2)).to_vec();
    let lock_region = uv_region(LOCK_BUTTON_RECT, 2);
    assert!(region_diff(&unlocked, &locked, lock_region) > 0);
    assert!(region_alpha_nonzero(&locked, lock_region) > 0);
    assert!(region_alpha_nonzero(&unlocked, lock_region) > 0);
    assert_eq!(
        region_alpha_nonzero(&locked, uv_region(MONITOR_BUTTON_RECT, 2)),
        0
    );
}

#[test]
fn picker_open_draws_right_side_dropdown_while_closed_stays_transparent() {
    let mut renderer = DesktopBarRenderer::new();
    let closed = renderer.render(&snapshot(false, false, 2)).to_vec();
    let open = renderer.render(&snapshot(false, true, 2)).to_vec();
    let picker_region = row_region(0, 4);
    let second_row = row_region(1, 4);
    assert_eq!(region_alpha_nonzero(&closed, picker_region), 0);
    assert_eq!(region_alpha_nonzero(&closed, second_row), 0);
    assert!(region_alpha_nonzero(&open, picker_region) > 0);
    assert!(region_alpha_nonzero(&open, second_row) > 0);
    assert!(region_diff(&closed, &open, picker_region) > 0);
}

#[test]
fn hovered_and_pressed_states_update_rendered_pixels() {
    let mut renderer = DesktopBarRenderer::new();
    let normal = renderer.render(&snapshot(false, false, 2)).to_vec();
    for action in [ToggleLock, ToggleMonitorPicker] {
        let hovered = render_with(
            &mut renderer,
            &snapshot(false, false, 2),
            Some(action),
            None,
        );
        assert_ne!(normal, hovered, "{action:?} hover must redraw");
        let pressed = render_with(
            &mut renderer,
            &snapshot(false, false, 2),
            Some(action),
            Some(action),
        );
        assert_ne!(hovered, pressed, "{action:?} press must redraw");
    }

    let picker_base = snapshot(false, true, 2);
    let picker_normal = renderer.render(&picker_base).to_vec();
    let row_hover = render_with(&mut renderer, &picker_base, Some(SelectMonitor(1)), None);
    assert_ne!(picker_normal, row_hover, "SelectMonitor hover must redraw");
    let row_press = render_with(
        &mut renderer,
        &picker_base,
        Some(SelectMonitor(1)),
        Some(SelectMonitor(1)),
    );
    assert_ne!(row_hover, row_press, "SelectMonitor press must redraw");
    assert_eq!(renderer.render_count(), 8);
}

#[test]
fn zero_and_four_monitors_render_cleanly() {
    let mut renderer = DesktopBarRenderer::new();
    for count in [0usize, 4] {
        for open in [false, true] {
            let frame = renderer.render(&snapshot(false, open, count)).to_vec();
            assert_eq!(frame.len(), TEX_BYTES);
            if count == 0 && open {
                assert_eq!(region_alpha_nonzero(&frame, row_region(0, 4)), 0);
            }
        }
    }
    let open_four = renderer.render(&snapshot(false, true, 4)).to_vec();
    assert!(region_alpha_nonzero(&open_four, row_region(3, 4)) > 0);
    assert_eq!(renderer.render_count(), 5);
}
