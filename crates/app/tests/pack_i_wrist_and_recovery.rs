use app::{
    WRIST_TEX_HEIGHT, WRIST_TEX_WIDTH, WristUiRenderer, WristUiSnapshot, should_refresh_monitors,
    should_restart_wgc,
};
use domain::{AppConfig, AppState, DeviceBattery, MAX_TRACKED_DEVICES, MonitorLayout, MonitorRect};

fn base_snapshot() -> WristUiSnapshot {
    let layout = MonitorLayout::from_monitors(&[MonitorRect {
        left: 0,
        top: 0,
        width: 1920,
        height: 1080,
        is_primary: true,
    }]);
    let state = AppState::new(AppConfig::default(), layout);
    WristUiSnapshot::from_state(&state, (12, 34, 56))
}

fn pixel(bytes: &[u8], x: u32, y: u32) -> [u8; 4] {
    let idx = ((y * WRIST_TEX_WIDTH + x) * 4) as usize;
    [bytes[idx], bytes[idx + 1], bytes[idx + 2], bytes[idx + 3]]
}

fn region_changed(a: &[u8], b: &[u8], x0: u32, y0: u32, x1: u32, y1: u32) -> usize {
    assert_eq!(a.len(), b.len());
    let mut changed = 0usize;
    for y in y0..y1 {
        for x in x0..x1 {
            let idx = ((y * WRIST_TEX_WIDTH + x) * 4) as usize;
            if a[idx..idx + 4] != b[idx..idx + 4] {
                changed += 1;
            }
        }
    }
    changed
}

#[test]
fn wrist_ui_bgra_channel_order_matches_battery_bar_colors() {
    let mut renderer = WristUiRenderer::new();
    let cases = [
        (0.10_f32, false, [232u8, 72, 72]), // low battery red
        (0.70, false, [56, 200, 118]),      // healthy green
        (0.90, true, [64, 180, 255]),       // charging blue
    ];
    for (level, is_charging, rgb) in cases {
        let mut snap = base_snapshot();
        snap.batteries = [DeviceBattery::default(); MAX_TRACKED_DEVICES];
        snap.batteries[0] = DeviceBattery {
            present: true,
            level,
            is_charging,
        };
        let bytes = renderer.render(&snap);
        let px = pixel(bytes, 29, 88);
        assert_eq!(px[0], rgb[2], "B must be at BGRA offset 0");
        assert_eq!(px[1], rgb[1], "G must be at BGRA offset 1");
        assert_eq!(px[2], rgb[0], "R must be at BGRA offset 2");
        assert_eq!(px[3], 255, "A must be at BGRA offset 3");
    }
}

#[test]
fn eight_device_battery_rendering_has_non_background_second_row_pixels() {
    let mut renderer = WristUiRenderer::new();
    let mut snap = base_snapshot();
    snap.batteries = [DeviceBattery::default(); MAX_TRACKED_DEVICES];
    for (idx, bat) in snap.batteries.iter_mut().enumerate() {
        *bat = DeviceBattery {
            present: true,
            level: 0.9 - idx as f32 * 0.1,
            is_charging: idx % 2 == 1,
        };
    }
    let bytes = renderer.render(&snap);
    let background = pixel(bytes, 0, 0);
    assert!(snap.batteries.iter().all(|b| b.present));
    for col in 0..4u32 {
        let x0 = 20 + col * 120;
        let x1 = x0 + 112;
        let mut non_background = 0usize;
        for y in 102..140 {
            for x in x0..x1 {
                if pixel(bytes, x, y) != background {
                    non_background += 1;
                }
            }
        }
        assert!(
            non_background > 100,
            "second row column {col} must contain battery pill pixels, got {non_background}"
        );
    }
}

#[test]
fn launcher_button_pixels_distinguish_visible_state_toggles() {
    let mut renderer = WristUiRenderer::new();
    let base = base_snapshot();
    assert!(base.desktop_visible && !base.keyboard_visible);
    let base_bytes = renderer.render(&base).to_vec();

    let mut desktop_off = base.clone();
    desktop_off.desktop_visible = false;
    let desktop_off_bytes = renderer.render(&desktop_off).to_vec();
    assert!(
        region_changed(&base_bytes, &desktop_off_bytes, 20, 162, 246, 253) > 0,
        "desktop_visible toggle must change ToggleDesktop button pixels"
    );

    let mut keyboard_on = base.clone();
    keyboard_on.keyboard_visible = true;
    let keyboard_on_bytes = renderer.render(&keyboard_on).to_vec();
    assert!(
        region_changed(&base_bytes, &keyboard_on_bytes, 20, 269, 246, 361) > 0,
        "keyboard_visible toggle must change ToggleKeyboard button pixels"
    );
    assert_eq!(WRIST_TEX_HEIGHT, 384);
}

#[test]
fn recovery_edge_cases_handle_zero_and_recovered_monitors() {
    // Monitor count drops to zero: closed or layout change must trigger refresh.
    assert!(should_refresh_monitors(false, true, false, true));
    assert!(should_refresh_monitors(true, false, false, false));
    assert!(!should_refresh_monitors(false, false, false, false));

    // Recovery: monitors exist again while capture is inactive -> retry.
    assert!(should_refresh_monitors(false, false, true, false));
    assert!(should_refresh_monitors(false, true, true, false));
    assert!(!should_refresh_monitors(false, false, true, true));

    // WGC restart on close, zero-monitor stop, recovery, and steady state.
    assert!(should_restart_wgc(true, Some(10), Some(10), Some(10)));
    assert!(should_restart_wgc(false, Some(10), None, Some(10)));
    assert!(!should_restart_wgc(false, None, None, None));
    assert!(should_restart_wgc(false, None, Some(20), None));
    assert!(should_restart_wgc(false, Some(20), Some(20), None));
    assert!(!should_restart_wgc(false, Some(20), Some(20), Some(20)));
    assert!(should_restart_wgc(false, Some(10), Some(20), Some(10)));
}
