use crate::common::{
    ray_missing_all, single_monitor, wrist_cfg_zero_offset, wrist_frame, wrist_left_facing_hmd,
};
use domain::{AppCommand, AppState, FrameInput, WallClockKey, WristToast, new_command_buffer};

use super::support::hidden_input;

#[test]
fn removed_os_toast_id_removes_entry_and_marks_toast_dirty_hidden_and_visible() {
    let cfg = wrist_cfg_zero_offset();
    let mut cmds = new_command_buffer();

    let mut hidden = AppState::new(cfg, single_monitor());
    hidden.wrist.push_toast(WristToast::windows(100), 50);
    hidden.wrist.toast_dirty = false;
    let mut hidden_frame = FrameInput {
        now_ms: 200,
        dt_secs: 1.0 / 90.0,
        removed_os_toast_id: Some(100),
        ..Default::default()
    };
    hidden.tick(&hidden_frame, &cfg, &mut cmds);
    assert!(!hidden.wrist.visible);
    assert!(hidden.wrist.toast_list.is_empty());
    assert!(hidden.wrist.toast_dirty);
    assert!(
        !cmds
            .iter()
            .any(|cmd| matches!(cmd, AppCommand::DismissOsNotification { .. }))
    );
    hidden_frame.now_ms = 211;
    hidden_frame.removed_os_toast_id = None;
    hidden.tick(&hidden_frame, &cfg, &mut cmds);
    assert!(hidden.wrist.toast_list.is_empty());
    assert!(hidden.wrist.toast_dirty);

    let mut visible = AppState::new(cfg, single_monitor());
    visible.wrist.push_toast(WristToast::windows(100), 50);
    visible.wrist.toast_dirty = false;
    let left = wrist_left_facing_hmd();
    let visible_frame = FrameInput {
        now_ms: 300,
        dt_secs: 1.0 / 90.0,
        left,
        right: ray_missing_all(),
        removed_os_toast_id: Some(100),
        ..Default::default()
    };
    visible.tick(&visible_frame, &cfg, &mut cmds);
    assert!(visible.wrist.visible);
    assert!(visible.wrist.toast_list.is_empty());
    assert!(visible.wrist.toast_dirty);
    assert!(
        !cmds
            .iter()
            .any(|cmd| matches!(cmd, AppCommand::DismissOsNotification { .. }))
    );
}

#[test]
fn wall_clock_minute_change_marks_toast_dirty_hidden_and_redraws_when_visible() {
    let cfg = wrist_cfg_zero_offset();
    let key34 = WallClockKey::new(12, 21, 1, 12, 34);
    let key35 = WallClockKey::new(12, 21, 1, 12, 35);
    let mut cmds = new_command_buffer();

    let mut hidden = AppState::new(cfg, single_monitor());
    hidden.wrist.push_toast(WristToast::windows(7), 100);
    hidden.tick_with_clock(&hidden_input(200, None), &cfg, Some(key34), &mut cmds);
    hidden.wrist.toast_dirty = false;
    hidden.tick_with_clock(&hidden_input(211, None), &cfg, Some(key35), &mut cmds);
    assert!(!hidden.wrist.visible);
    assert!(!hidden.wrist.toast_dirty);
    assert!(!cmds.contains(&AppCommand::RedrawWristToast));

    let left = wrist_left_facing_hmd();
    let mut visible = AppState::new(cfg, single_monitor());
    visible.wrist.push_toast(WristToast::windows(7), 100);
    visible.tick_with_clock(
        &wrist_frame(300, left, ray_missing_all()),
        &cfg,
        Some(key34),
        &mut cmds,
    );
    assert!(visible.wrist.visible);
    visible.tick_with_clock(
        &wrist_frame(311, left, ray_missing_all()),
        &cfg,
        Some(key35),
        &mut cmds,
    );
    assert_eq!(visible.wrist.last_clock_key, Some(key35));
    assert!(cmds.contains(&AppCommand::RedrawWristToast));
    visible.tick_with_clock(
        &wrist_frame(322, left, ray_missing_all()),
        &cfg,
        Some(key35),
        &mut cmds,
    );
    assert!(!cmds.contains(&AppCommand::RedrawWristToast));
}

#[test]
fn re_showing_wrist_with_queued_toast_marks_toast_dirty() {
    let cfg = wrist_cfg_zero_offset();
    let mut state = AppState::new(cfg, single_monitor());
    state.wrist.push_toast(WristToast::windows(55), 100);
    state.wrist.toast_dirty = false;
    state.wrist.on_became_visible(500);
    assert!(state.wrist.toast_dirty);
    assert_eq!(state.wrist.toast_list.len(), 1);
}
