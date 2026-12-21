use app::{
    clamp_wall_clock, current_wall_clock, install_ctrl_handler, is_stop_requested, request_stop,
    reset_stop_flag, sync_monitor_topology,
};
use domain::{
    AppCommand, AppConfig, AppState, FrameInput, MonitorRect, OverlayId, WallClockKey,
    new_command_buffer,
};
use platform_win::{MonitorInfo, build_monitor_snapshot};

struct ResetStopOnDrop;

impl Drop for ResetStopOnDrop {
    fn drop(&mut self) {
        reset_stop_flag();
    }
}

fn make_monitor(hmonitor: isize, left: i32, width: i32, height: i32, primary: bool) -> MonitorInfo {
    MonitorInfo {
        hmonitor,
        rect: MonitorRect {
            left,
            top: 0,
            width,
            height,
            is_primary: primary,
        },
    }
}

#[test]
fn current_wall_clock_and_clamp_wall_clock_return_valid_ranges() {
    let clock = current_wall_clock();
    assert!((1..=12).contains(&clock.month), "month: {}", clock.month);
    assert!((1..=31).contains(&clock.day), "day: {}", clock.day);
    assert!(clock.weekday <= 6, "weekday: {}", clock.weekday);
    assert!(clock.hour < 24, "hour: {}", clock.hour);
    assert!(clock.minute < 60, "minute: {}", clock.minute);

    assert_eq!(
        clamp_wall_clock(0, 0, 0, 0, 0),
        WallClockKey::new(1, 1, 0, 0, 0)
    );
    assert_eq!(
        clamp_wall_clock(12, 31, 6, 23, 59),
        WallClockKey::new(12, 31, 6, 23, 59)
    );
    assert_eq!(
        clamp_wall_clock(13, 32, 7, 24, 60),
        WallClockKey::new(12, 31, 6, 23, 59)
    );
    assert_eq!(
        clamp_wall_clock(u16::MAX, u16::MAX, u16::MAX, u16::MAX, u16::MAX),
        WallClockKey::new(12, 31, 6, 23, 59)
    );
    assert_eq!(
        clamp_wall_clock(9, 5, 2, 9, 42),
        WallClockKey::new(9, 5, 2, 9, 42)
    );
}

#[test]
fn ctrl_handler_guard_and_stop_flag_lifecycle() {
    let _reset_guard = ResetStopOnDrop;

    reset_stop_flag();
    assert!(!is_stop_requested());

    request_stop();
    assert!(is_stop_requested());

    reset_stop_flag();
    assert!(!is_stop_requested());

    let handler_guard = install_ctrl_handler().expect("install SetConsoleCtrlHandler");
    request_stop();
    assert!(is_stop_requested());
    drop(handler_guard);

    // Re-installing after Drop proves the first guard cleanly unregistered the handler.
    let second_guard = install_ctrl_handler().expect("re-install SetConsoleCtrlHandler");
    drop(second_guard);

    reset_stop_flag();
    assert!(!is_stop_requested());
}

#[test]
fn sync_monitor_topology_disconnect_falls_back_to_primary_and_emits_width() {
    let primary = make_monitor(100, 0, 1920, 1080, true);
    let portrait = make_monitor(200, 1920, 1080, 1920, false);
    let initial_snap = build_monitor_snapshot(&[primary, portrait], (0, 0, 3000, 1920));

    let mut cfg = AppConfig::default();
    cfg.display.initial_monitor = 1;
    let mut state = AppState::new(cfg, initial_snap.layout.clone());
    assert_eq!(state.current_monitor_idx, 1);

    // Initial tick places desktop and clears initial dirty flags.
    let input = FrameInput::default();
    let mut cmds = new_command_buffer();
    state.tick(&input, &cfg, &mut cmds);
    state.wrist.dirty = false;
    let portrait_dims = state.desktop_dimensions();
    assert!(
        portrait_dims.0 < portrait_dims.1,
        "selected secondary monitor should have portrait aspect: {portrait_dims:?}"
    );

    // Secondary monitor disconnects -> only primary 16:9 monitor remains.
    let after_disconnect = build_monitor_snapshot(&[primary], (0, 0, 1920, 1080));
    let next_hmon = sync_monitor_topology(Some(200), &after_disconnect, &mut state);

    assert_eq!(next_hmon, Some(100));
    assert_eq!(state.current_monitor_idx, 0);
    assert!(
        state.wrist.dirty,
        "wrist UI must be marked dirty after topology change"
    );

    let landscape_dims = state.desktop_dimensions();
    assert!(
        landscape_dims.0 > landscape_dims.1,
        "fallback primary monitor should have landscape aspect: {landscape_dims:?}"
    );
    let ratio = landscape_dims.0 / landscape_dims.1;
    assert!(
        (ratio - (1920.0 / 1080.0)).abs() < 1e-4,
        "expected 16:9 aspect ratio, got {ratio}"
    );

    state.tick(&input, &cfg, &mut cmds);
    let width_cmd = cmds.iter().find_map(|c| match c {
        AppCommand::SetOverlayWidth {
            target: OverlayId::Desktop,
            width_meters,
        } => Some(*width_meters),
        _ => None,
    });
    let emitted_width = width_cmd.expect("next tick must emit SetOverlayWidth for Desktop");
    assert!(
        (emitted_width - landscape_dims.0).abs() < 1e-5,
        "emitted width {emitted_width} != expected {}",
        landscape_dims.0
    );
}

#[test]
fn sync_monitor_topology_tracks_same_hmonitor_across_index_shifts() {
    let m0 = make_monitor(100, 0, 1920, 1080, true);
    let m1 = make_monitor(200, 1920, 1280, 720, false);
    let m2 = make_monitor(300, 3200, 2560, 1080, false);
    let snap3 = build_monitor_snapshot(&[m0, m1, m2], (0, 0, 5760, 1080));

    let mut cfg = AppConfig::default();
    cfg.display.initial_monitor = 2;
    let mut state = AppState::new(cfg, snap3.layout.clone());
    assert_eq!(state.current_monitor_idx, 2);

    // Removing m1 shifts m2 (hmonitor=300) from index 2 to index 1.
    state.wrist.dirty = false;
    let snap_removed = build_monitor_snapshot(&[m0, m2], (0, 0, 4480, 1080));
    let tracked = sync_monitor_topology(Some(300), &snap_removed, &mut state);
    assert_eq!(tracked, Some(300));
    assert_eq!(state.current_monitor_idx, 1);
    assert!(state.wrist.dirty);

    // Inserting a new monitor before m2 shifts m2 (hmonitor=300) from index 1 to index 2.
    state.wrist.dirty = false;
    let m_new = make_monitor(400, -1920, 1920, 1080, false);
    let snap_added = build_monitor_snapshot(&[m0, m_new, m2], (-1920, 0, 6400, 1080));
    let tracked_again = sync_monitor_topology(Some(300), &snap_added, &mut state);
    assert_eq!(tracked_again, Some(300));
    assert_eq!(state.current_monitor_idx, 2);
    assert!(state.wrist.dirty);
}

#[test]
fn sync_monitor_topology_returns_none_when_zero_monitors_without_panicking() {
    let m0 = make_monitor(100, 0, 1920, 1080, true);
    let initial = build_monitor_snapshot(&[m0], (0, 0, 1920, 1080));
    let mut state = AppState::new(AppConfig::default(), initial.layout.clone());
    state.wrist.dirty = false;

    let empty = build_monitor_snapshot(&[], (0, 0, 0, 0));
    let next = sync_monitor_topology(Some(100), &empty, &mut state);

    assert_eq!(next, None);
    assert_eq!(state.current_monitor_idx, 0);
    assert!(state.wrist.dirty);
}
