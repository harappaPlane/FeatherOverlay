use crate::common;

use common::dual_monitors;
use domain::{
    AppCommand, AppConfig, AppState, CommandBuffer, MonitorLayout, MonitorRect, WindowId,
    new_command_buffer,
};
use glam::Affine3A;

fn config_with_initial_monitor(initial_monitor: usize) -> AppConfig {
    let mut cfg = AppConfig::default();
    cfg.display.initial_monitor = initial_monitor;
    cfg
}

fn three_monitors() -> MonitorLayout {
    MonitorLayout::from_monitors(&[
        MonitorRect {
            left: 0,
            top: 0,
            width: 1920,
            height: 1080,
            is_primary: false,
        },
        MonitorRect {
            left: 1920,
            top: 0,
            width: 2560,
            height: 1440,
            is_primary: true,
        },
        MonitorRect {
            left: -1280,
            top: 0,
            width: 1280,
            height: 1024,
            is_primary: false,
        },
    ])
}

fn attach_monitor_idx(cmds: &[AppCommand], window_id: WindowId) -> Option<usize> {
    cmds.iter().find_map(|cmd| match *cmd {
        AppCommand::AttachWindowMonitor {
            window_id: emitted_id,
            monitor_idx,
            ..
        } if emitted_id == window_id => Some(monitor_idx),
        _ => None,
    })
}

fn assert_add_window_uses(
    state: &mut AppState,
    cmds: &mut CommandBuffer,
    expected_window_id: WindowId,
    expected_monitor: usize,
) {
    cmds.clear();
    let wid = state
        .add_window(Affine3A::IDENTITY, cmds)
        .expect("add_window must succeed");
    assert_eq!(wid, expected_window_id);
    let window = state.window(wid).expect("added window must exist");
    assert_eq!(window.monitor_idx, expected_monitor);
    assert_eq!(attach_monitor_idx(cmds, wid), Some(expected_monitor));
}

#[test]
fn first_window_uses_valid_initial_monitor_then_picks_lowest_unused() {
    let cfg = config_with_initial_monitor(2);
    let mut state = AppState::new(cfg, three_monitors());
    let mut cmds = new_command_buffer();

    assert_add_window_uses(&mut state, &mut cmds, 0, 2);
    assert_eq!(state.window_count(), 1);
    assert_add_window_uses(&mut state, &mut cmds, 1, 0);
    assert_eq!(state.window_count(), 2);
    assert_add_window_uses(&mut state, &mut cmds, 2, 1);
    assert_eq!(state.window_count(), 3);
}

#[test]
fn out_of_range_initial_monitor_falls_back_to_zero() {
    for initial_monitor in [2_usize, 5] {
        let cfg = config_with_initial_monitor(initial_monitor);
        let mut state = AppState::new(cfg, dual_monitors());
        let mut cmds = new_command_buffer();

        assert_add_window_uses(&mut state, &mut cmds, 0, 0);
        assert_eq!(state.window_count(), 1);
        assert_add_window_uses(&mut state, &mut cmds, 1, 1);
        assert_eq!(state.window_count(), 2);
    }
}

#[test]
fn deleting_all_windows_reapplies_initial_monitor() {
    let cfg = config_with_initial_monitor(1);
    let mut state = AppState::new(cfg, dual_monitors());
    let mut cmds = new_command_buffer();

    assert_add_window_uses(&mut state, &mut cmds, 0, 1);
    cmds.clear();
    state.delete_window(0, &mut cmds);
    assert_eq!(state.window_count(), 0);
    assert!(
        cmds.iter()
            .any(|cmd| matches!(cmd, AppCommand::DetachWindow { window_id: 0 }))
    );

    assert_add_window_uses(&mut state, &mut cmds, 0, 1);
    assert_eq!(state.window_count(), 1);
}

#[test]
fn empty_monitor_layout_falls_back_to_zero_without_panicking() {
    let cfg = config_with_initial_monitor(3);
    let layout = MonitorLayout::default();
    assert!(layout.monitors.is_empty());
    let mut state = AppState::new(cfg, layout);
    let mut cmds = new_command_buffer();

    assert_add_window_uses(&mut state, &mut cmds, 0, 0);
    assert_eq!(state.window_count(), 1);
}
