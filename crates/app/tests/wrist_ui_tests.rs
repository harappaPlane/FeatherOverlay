use app::{WRIST_TEX_HEIGHT, WRIST_TEX_WIDTH, WristUiRenderer, WristUiSnapshot};
use domain::{
    AppConfig, AppState, DeviceBattery, Hand, KeyboardLayoutKind, MAX_TRACKED_DEVICES,
    MonitorLayout, MonitorRect, WristButtonAction,
};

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

#[test]
fn launcher_and_quick_settings_produce_valid_bgra8_buffers() {
    let mut renderer = WristUiRenderer::new();
    assert_eq!(renderer.dimensions(), (WRIST_TEX_WIDTH, WRIST_TEX_HEIGHT));
    assert_eq!(renderer.render_count(), 0);
    let expected_len = (WRIST_TEX_WIDTH * WRIST_TEX_HEIGHT * 4) as usize;
    assert_eq!(renderer.bgra_bytes().len(), expected_len);

    let launcher_bytes = renderer.render(&base_snapshot(false)).to_vec();
    assert_eq!(launcher_bytes.len(), expected_len);
    assert!(launcher_bytes.iter().any(|&b| b != 0));
    assert_eq!(renderer.render_count(), 1);

    let settings_bytes = renderer.render(&base_snapshot(true)).to_vec();
    assert_eq!(settings_bytes.len(), expected_len);
    assert!(settings_bytes.iter().any(|&b| b != 0));
    assert_eq!(renderer.render_count(), 2);

    assert_ne!(
        launcher_bytes, settings_bytes,
        "launcher and quick-settings modes must render distinct frames"
    );
}

#[test]
fn hover_and_press_states_update_rendered_pixels() {
    let mut renderer = WristUiRenderer::new();

    let normal_snap = base_snapshot(false);
    let normal = renderer.render(&normal_snap).to_vec();

    let mut hovered_snap = normal_snap.clone();
    hovered_snap.hovered_btn = Some(WristButtonAction::ToggleDesktop);
    let hovered = renderer.render(&hovered_snap).to_vec();
    assert_ne!(normal, hovered, "hover state must change button pixels");

    let mut pressed_snap = hovered_snap;
    pressed_snap.pressed_btn = Some(WristButtonAction::ToggleDesktop);
    let pressed = renderer.render(&pressed_snap).to_vec();
    assert_ne!(hovered, pressed, "pressed state must change button pixels");
}

#[test]
fn clock_and_battery_changes_update_launcher_pixels() {
    let mut renderer = WristUiRenderer::new();

    let snap_t0 = base_snapshot(false);
    let frame_t0 = renderer.render(&snap_t0).to_vec();

    let mut snap_t1 = snap_t0.clone();
    snap_t1.clock_hms = (12, 34, 57);
    let frame_t1 = renderer.render(&snap_t1).to_vec();
    assert_ne!(frame_t0, frame_t1, "clock tick must update rendered pixels");

    let mut snap_bat = snap_t1;
    snap_bat.batteries = [DeviceBattery::default(); MAX_TRACKED_DEVICES];
    snap_bat.batteries[0] = DeviceBattery {
        present: true,
        level: 0.85,
        is_charging: false,
    };
    snap_bat.batteries[1] = DeviceBattery {
        present: true,
        level: 0.42,
        is_charging: true,
    };
    let frame_bat = renderer.render(&snap_bat).to_vec();
    assert_ne!(
        frame_t1, frame_bat,
        "battery status change must update rendered pixels"
    );
}

#[test]
fn quick_settings_config_changes_update_rendered_pixels() {
    let mut renderer = WristUiRenderer::new();
    let base = base_snapshot(true);
    let base_bytes = renderer.render(&base).to_vec();

    let mut fps_snap = base.clone();
    fps_snap.config.performance.capture_fps = 60;
    let fps_bytes = renderer.render(&fps_snap).to_vec();
    assert_ne!(base_bytes, fps_bytes, "capture_fps change must redraw");

    let mut hand_snap = fps_snap.clone();
    hand_snap.config.wrist.hand = Hand::Right;
    let hand_bytes = renderer.render(&hand_snap).to_vec();
    assert_ne!(fps_bytes, hand_bytes, "wrist.hand change must redraw");

    let mut layout_snap = hand_snap.clone();
    layout_snap.config.keyboard.layout = KeyboardLayoutKind::Us;
    let layout_bytes = renderer.render(&layout_snap).to_vec();
    assert_ne!(
        hand_bytes, layout_bytes,
        "keyboard.layout change must redraw"
    );

    let mut diag_snap = layout_snap;
    diag_snap.config.display.diagonal_meters = 2.10;
    diag_snap.config.display.opacity = 0.60;
    let diag_bytes = renderer.render(&diag_snap).to_vec();
    assert_ne!(
        layout_bytes, diag_bytes,
        "diagonal/opacity change must redraw"
    );
}

fn battery_snapshot(present_count: usize) -> WristUiSnapshot {
    let mut snap = base_snapshot(false);
    snap.batteries = [DeviceBattery::default(); MAX_TRACKED_DEVICES];
    for (idx, bat) in snap.batteries.iter_mut().enumerate().take(present_count) {
        *bat = DeviceBattery {
            present: true,
            level: 0.9 - idx as f32 * 0.1,
            is_charging: idx % 2 == 1,
        };
    }
    snap
}

fn second_row_diff_count(a: &[u8], b: &[u8]) -> usize {
    let width = WRIST_TEX_WIDTH as usize;
    let mut changed = 0usize;
    for y in 102..140 {
        for x in 0..width {
            let idx = (y * width + x) * 4;
            if a[idx..idx + 4] != b[idx..idx + 4] {
                changed += 1;
            }
        }
    }
    changed
}

#[test]
fn eight_devices_render_in_two_rows_on_launcher() {
    let mut renderer = WristUiRenderer::new();
    let four = battery_snapshot(4);
    let eight = battery_snapshot(8);
    assert!(eight.batteries[0..8].iter().all(|b| b.present));
    assert!(four.batteries[4..8].iter().all(|b| !b.present));

    let four_bytes = renderer.render(&four).to_vec();
    let eight_bytes = renderer.render(&eight).to_vec();
    assert_ne!(
        four_bytes, eight_bytes,
        "8-device launcher must differ from 4-device launcher"
    );
    let changed = second_row_diff_count(&four_bytes, &eight_bytes);
    assert!(
        changed > 0,
        "devices T2..T5 must render in second battery row (y in 102..140)"
    );

    // Each of slots 4..=7 (T2..T5) must individually contribute pixels to row 2.
    for idx in 4..8 {
        let mut without_one = eight.clone();
        without_one.batteries[idx].present = false;
        let without_bytes = renderer.render(&without_one).to_vec();
        assert!(
            second_row_diff_count(&eight_bytes, &without_bytes) > 0,
            "device slot {idx} must render in the second battery row"
        );
    }
}
