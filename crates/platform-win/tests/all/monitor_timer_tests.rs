use std::time::Duration;

use domain::{MAX_MONITORS, MonitorRect};
use platform_win::{
    HighResTimer, MonitorInfo, PlatformError, build_monitor_snapshot, compute_layout_hash,
    duration_to_due_time_100ns, enable_per_monitor_dpi_awareness_v2, enumerate_monitors,
};

fn mon(
    hmonitor: isize,
    left: i32,
    top: i32,
    width: i32,
    height: i32,
    is_primary: bool,
) -> MonitorInfo {
    MonitorInfo {
        hmonitor,
        rect: MonitorRect {
            left,
            top,
            width,
            height,
            is_primary,
        },
    }
}

#[test]
fn build_monitor_snapshot_places_primary_first_and_handles_negative_coords() {
    let raw = [
        mon(200, -1920, -200, 1920, 1080, false),
        mon(100, 0, 0, 2560, 1440, true),
        mon(300, 2560, 0, 1280, 1024, false),
    ];

    let snap = build_monitor_snapshot(&raw, (-1920, -200, 5760, 1640));
    assert_eq!(snap.monitors.len(), 3);
    assert_eq!(snap.monitors[0].hmonitor, 100);
    assert!(snap.monitors[0].rect.is_primary);
    // Relative order of secondary monitors is preserved.
    assert_eq!(snap.monitors[1].hmonitor, 200);
    assert_eq!(snap.monitors[2].hmonitor, 300);

    assert_eq!(snap.layout.virtual_x, -1920);
    assert_eq!(snap.layout.virtual_y, -200);
    assert_eq!(snap.layout.virtual_width, 5760);
    assert_eq!(snap.layout.virtual_height, 1640);
    assert_eq!(snap.layout.primary_index(), 0);

    assert_eq!(snap.hmonitor_at(0), Ok(100));
    assert_eq!(snap.hmonitor_at(1), Ok(200));
    assert_eq!(
        snap.hmonitor_at(5),
        Err(PlatformError::InvalidMonitorIndex { index: 5, count: 3 })
    );
    assert_eq!(snap.find_by_hmonitor(300), Some(2));
    assert_eq!(snap.find_by_hmonitor(999), None);
}

#[test]
fn build_monitor_snapshot_caps_at_max_monitors_and_handles_empty() {
    let empty = build_monitor_snapshot(&[], (0, 0, 0, 0));
    assert!(empty.monitors.is_empty());
    assert!(empty.layout.monitors.is_empty());

    let many: Vec<MonitorInfo> = (0..(MAX_MONITORS + 3))
        .map(|i| mon(10 + i as isize, (i as i32) * 1920, 0, 1920, 1080, i == 5))
        .collect();
    let capped = build_monitor_snapshot(&many, (0, 0, 0, 0));
    assert_eq!(capped.monitors.len(), MAX_MONITORS);
    assert_eq!(capped.monitors[0].hmonitor, 15);
}

#[test]
fn layout_hash_is_deterministic_and_detects_topology_changes() {
    let base = [
        mon(100, 0, 0, 1920, 1080, true),
        mon(200, -1920, 0, 1920, 1080, false),
    ];
    let s1 = build_monitor_snapshot(&base, (-1920, 0, 3840, 1080));
    let s2 = build_monitor_snapshot(&base, (-1920, 0, 3840, 1080));
    assert_eq!(s1.layout_hash, s2.layout_hash);
    assert_eq!(
        s1.layout_hash,
        compute_layout_hash(&s1.monitors, (-1920, 0, 3840, 1080))
    );

    // Resolution change
    let resized = [
        mon(100, 0, 0, 2560, 1440, true),
        mon(200, -1920, 0, 1920, 1080, false),
    ];
    let s_resized = build_monitor_snapshot(&resized, (-1920, 0, 4480, 1440));
    assert_ne!(s1.layout_hash, s_resized.layout_hash);

    // Position change
    let moved = [
        mon(100, 0, 0, 1920, 1080, true),
        mon(200, 1920, 0, 1920, 1080, false),
    ];
    let s_moved = build_monitor_snapshot(&moved, (0, 0, 3840, 1080));
    assert_ne!(s1.layout_hash, s_moved.layout_hash);

    // HMONITOR change
    let re_id = [
        mon(100, 0, 0, 1920, 1080, true),
        mon(201, -1920, 0, 1920, 1080, false),
    ];
    let s_re_id = build_monitor_snapshot(&re_id, (-1920, 0, 3840, 1080));
    assert_ne!(s1.layout_hash, s_re_id.layout_hash);
}

#[test]
fn enumerate_monitors_works_on_windows_without_panicking() {
    let snapshot = enumerate_monitors().expect("EnumDisplayMonitors should succeed");
    assert_eq!(snapshot.monitors.len(), snapshot.layout.monitors.len());

    // On standard desktop sessions >= 1 valid monitor exists; on headless CI 0 is still safe.
    if !snapshot.monitors.is_empty() {
        for m in &snapshot.monitors {
            assert_ne!(m.hmonitor, 0);
            assert!(m.rect.width > 0);
            assert!(m.rect.height > 0);
        }
        if snapshot.monitors.iter().any(|m| m.rect.is_primary) {
            assert!(snapshot.monitors[0].rect.is_primary);
        }
        assert!(snapshot.layout.virtual_width > 0);
        assert!(snapshot.layout.virtual_height > 0);
    }
}

#[test]
fn high_res_timer_and_dpi_awareness_succeed_safely() {
    enable_per_monitor_dpi_awareness_v2().expect("first DPI awareness call should succeed");
    enable_per_monitor_dpi_awareness_v2().expect("repeated DPI awareness call should succeed");

    assert_eq!(duration_to_due_time_100ns(Duration::ZERO), 0);
    assert_eq!(duration_to_due_time_100ns(Duration::from_nanos(1)), -1);
    assert_eq!(
        duration_to_due_time_100ns(Duration::from_millis(1)),
        -10_000
    );

    let timer = HighResTimer::new().expect("HighResTimer::new should succeed");
    timer
        .sleep(Duration::ZERO)
        .expect("zero sleep should succeed");
    timer
        .sleep(Duration::from_millis(1))
        .expect("1ms high-res sleep should succeed");
    drop(timer);
}
