use crate::common;

use common::{
    frame, ray_missing_all, tap_wrist_button, wrist_cfg_zero_offset, wrist_frame,
    wrist_left_facing_hmd,
};
use domain::{
    AppCommand, AppState, ControllerSample, INITIAL_COMMAND_CAPACITY, MAX_DESKTOP_WINDOWS,
    MonitorLayout, MonitorRect, OverlayId, WristButtonAction, new_command_buffer,
};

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

#[test]
fn starts_with_zero_windows_and_no_initial_attach_command() {
    assert_eq!(MAX_DESKTOP_WINDOWS, 8);
    assert_eq!(INITIAL_COMMAND_CAPACITY, 224);
    let cfg = wrist_cfg_zero_offset();
    let mut state = AppState::new(cfg, three_monitors());
    let mut cmds = new_command_buffer();
    assert!(cmds.capacity() >= 224);
    assert_eq!(state.window_count(), 0);
    assert_eq!(state.visible_window_count(), 0);
    assert!(!state.is_desktop_visible());
    assert!(state.can_add_window());

    state.tick(&frame(10, ControllerSample::default()), &cfg, &mut cmds);
    assert_eq!(state.window_count(), 0);
    assert!(!state.is_desktop_visible());
    assert!(
        !cmds
            .iter()
            .any(|c| matches!(c, AppCommand::AttachWindowMonitor { .. }))
    );
    assert!(!cmds.iter().any(|c| matches!(
        c,
        AppCommand::SetOverlayVisible {
            target: OverlayId::Desktop(_),
            visible: true
        }
    )));
}

#[test]
fn add_window_prioritizes_undisplayed_monitors_then_primary_and_stops_at_eight() {
    let cfg = wrist_cfg_zero_offset();
    let layout = three_monitors();
    let primary_idx = layout.primary_index();
    assert_eq!(primary_idx, 1);

    let mut state = AppState::new(cfg, layout);
    let mut cmds = new_command_buffer();
    let left = wrist_left_facing_hmd();
    let mut t = 100_u64;
    state.tick(&wrist_frame(t, left, ray_missing_all()), &cfg, &mut cmds);
    assert!(state.wrist.visible);

    let mut attached = Vec::new();
    for expected_count in 1..=MAX_DESKTOP_WINDOWS {
        assert!(state.can_add_window());
        let rec = tap_wrist_button(
            &mut state,
            &cfg,
            left,
            WristButtonAction::AddWindow,
            &mut t,
            &mut cmds,
        );
        assert_eq!(state.window_count(), expected_count);
        assert_eq!(state.visible_window_count(), expected_count);
        assert!(state.is_desktop_visible());
        let (wid, midx, fps) = rec
            .iter()
            .find_map(|c| match *c {
                AppCommand::AttachWindowMonitor {
                    window_id,
                    monitor_idx,
                    fps,
                } => Some((window_id, monitor_idx, fps)),
                _ => None,
            })
            .expect("AddWindow must emit AttachWindowMonitor");
        assert_eq!(fps, cfg.performance.capture_fps);
        assert!(rec.contains(&AppCommand::RedrawDesktopBar(wid)));
        attached.push(midx);
    }

    let mut first_three = attached[..3].to_vec();
    first_three.sort_unstable();
    assert_eq!(first_three, vec![0, 1, 2]);
    assert!(attached[3..].iter().all(|&m| m == primary_idx));

    assert!(!state.can_add_window());
    let overflow = tap_wrist_button(
        &mut state,
        &cfg,
        left,
        WristButtonAction::AddWindow,
        &mut t,
        &mut cmds,
    );
    assert_eq!(state.window_count(), MAX_DESKTOP_WINDOWS);
    assert!(
        !overflow
            .iter()
            .any(|c| matches!(c, AppCommand::AttachWindowMonitor { .. }))
    );
}
