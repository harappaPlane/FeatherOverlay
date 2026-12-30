use app::{
    clamp_wall_clock, current_wall_clock, install_ctrl_handler, is_stop_requested, request_stop,
    reset_stop_flag, sync_monitor_topology,
};
use domain::{
    AppCommand, AppConfig, AppState, FrameInput, MAX_DESKTOP_WINDOWS, MonitorRect, OverlayId,
    WallClockKey, new_command_buffer,
};
use glam::Affine3A;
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
    assert!((1..=12).contains(&clock.month) && (1..=31).contains(&clock.day));
    assert!(clock.weekday <= 6 && clock.hour < 24 && clock.minute < 60);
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

    let guard1 = install_ctrl_handler().expect("install SetConsoleCtrlHandler");
    request_stop();
    assert!(is_stop_requested());
    drop(guard1);

    let guard2 = install_ctrl_handler().expect("re-install SetConsoleCtrlHandler");
    drop(guard2);
    reset_stop_flag();
    assert!(!is_stop_requested());
}

#[test]
fn sync_monitor_topology_disconnect_falls_back_to_primary_and_emits_width() {
    let primary = make_monitor(100, 0, 1920, 1080, true);
    let portrait = make_monitor(200, 1920, 1080, 1920, false);
    let initial_snap = build_monitor_snapshot(&[primary, portrait], (0, 0, 3000, 1920));

    let cfg = AppConfig::default();
    let mut state = AppState::new(cfg, initial_snap.layout.clone());
    let mut cmds = new_command_buffer();
    state.add_window(Affine3A::IDENTITY, &mut cmds).unwrap(); // w0 -> monitor 0 (100)
    state.add_window(Affine3A::IDENTITY, &mut cmds).unwrap(); // w1 -> monitor 1 (200)
    assert_eq!(state.window(1).unwrap().monitor_idx, 1);

    let input = FrameInput::default();
    state.tick(&input, &cfg, &mut cmds);
    state.wrist.dirty = false;
    let portrait_dims = state.window(1).unwrap().size;
    assert!(portrait_dims.0 < portrait_dims.1);

    // Secondary monitor (200) disconnects -> window 1 falls back to primary (100, idx 0).
    let after_disconnect = build_monitor_snapshot(&[primary], (0, 0, 1920, 1080));
    let mut prev_hmons = [None; MAX_DESKTOP_WINDOWS];
    prev_hmons[0] = Some(100);
    prev_hmons[1] = Some(200);
    let remapped = sync_monitor_topology(prev_hmons, &after_disconnect, &mut state);
    assert_eq!(remapped[0], Some(0));
    assert_eq!(remapped[1], Some(0));
    assert_eq!(state.window(1).unwrap().monitor_idx, 0);
    assert!(state.wrist.dirty);

    let landscape_dims = state.window(1).unwrap().size;
    assert!(landscape_dims.0 > landscape_dims.1);
    assert!(((landscape_dims.0 / landscape_dims.1) - (1920.0 / 1080.0)).abs() < 1e-4);

    state.tick(&input, &cfg, &mut cmds);
    let emitted_width = cmds
        .iter()
        .find_map(|c| match *c {
            AppCommand::SetOverlayWidth {
                target: OverlayId::Desktop(1),
                width_meters,
            } => Some(width_meters),
            _ => None,
        })
        .expect("next tick must emit SetOverlayWidth for Desktop(1)");
    assert!((emitted_width - landscape_dims.0).abs() < 1e-5);
}

#[test]
fn sync_monitor_topology_tracks_same_hmonitor_across_index_shifts() {
    let m0 = make_monitor(100, 0, 1920, 1080, true);
    let m1 = make_monitor(200, 1920, 1280, 720, false);
    let m2 = make_monitor(300, 3200, 2560, 1080, false);
    let snap3 = build_monitor_snapshot(&[m0, m1, m2], (0, 0, 5760, 1080));

    let mut state = AppState::new(AppConfig::default(), snap3.layout.clone());
    let mut cmds = new_command_buffer();
    state.add_window(Affine3A::IDENTITY, &mut cmds).unwrap();
    state.window_mut(0).unwrap().monitor_idx = 2;

    // Removing m1 shifts m2 (hmonitor=300) from index 2 to index 1.
    state.wrist.dirty = false;
    let snap_removed = build_monitor_snapshot(&[m0, m2], (0, 0, 4480, 1080));
    let mut prev = [None; MAX_DESKTOP_WINDOWS];
    prev[0] = Some(300);
    let tracked = sync_monitor_topology(prev, &snap_removed, &mut state);
    assert_eq!(tracked[0], Some(1));
    assert_eq!(state.window(0).unwrap().monitor_idx, 1);
    assert!(state.wrist.dirty);

    // Inserting a new monitor before m2 shifts m2 (300) from index 1 to index 2.
    state.wrist.dirty = false;
    let m_new = make_monitor(400, -1920, 1920, 1080, false);
    let snap_added = build_monitor_snapshot(&[m0, m_new, m2], (-1920, 0, 6400, 1080));
    let tracked_again = sync_monitor_topology(prev, &snap_added, &mut state);
    assert_eq!(tracked_again[0], Some(2));
    assert_eq!(state.window(0).unwrap().monitor_idx, 2);
    assert!(state.wrist.dirty);
}

#[test]
fn sync_monitor_topology_clamps_to_zero_when_zero_monitors_without_panicking() {
    let m0 = make_monitor(100, 0, 1920, 1080, true);
    let initial = build_monitor_snapshot(&[m0], (0, 0, 1920, 1080));
    let mut state = AppState::new(AppConfig::default(), initial.layout.clone());
    let mut cmds = new_command_buffer();
    state.add_window(Affine3A::IDENTITY, &mut cmds).unwrap();
    state.wrist.dirty = false;

    let empty = build_monitor_snapshot(&[], (0, 0, 0, 0));
    let mut prev = [None; MAX_DESKTOP_WINDOWS];
    prev[0] = Some(100);
    let next = sync_monitor_topology(prev, &empty, &mut state);
    assert_eq!(next[0], Some(0));
    assert_eq!(next[1], None);
    assert!(empty.hmonitor_at(0).is_err());
    assert_eq!(state.window(0).unwrap().monitor_idx, 0);
    assert!(state.wrist.dirty);
}
