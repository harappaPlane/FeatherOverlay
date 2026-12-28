use super::rig::{Rig, right_haptic};
use crate::common::satellite_support::uv_px;
use crate::common::{ray_missing_all, wrist_cfg_zero_offset};
use domain::{AppCommand, HapticKind, MediaControlCmd, MediaTickState, WristMediaHit};

#[test]
fn media_matching_seekbar_and_nonfinite_guards() {
    let mut rig = Rig::new();
    let media_w = rig.settle_media();
    rig.media = MediaTickState {
        generation: 1,
        has_session: true,
        is_playing: true,
        can_seek: true,
        position_secs: 10,
        duration_secs: 120,
    };
    rig.tick(ray_missing_all());
    let prev = uv_px(347.0, 44.0, 512.0, 116.0);
    let next = uv_px(471.0, 44.0, 512.0, 116.0);
    let mut right = rig.aim_media(media_w, prev);
    right.trigger_value = 1.0;
    rig.tick(right);
    assert_eq!(rig.state.wrist.media_pressed, Some(WristMediaHit::Prev));
    let mut moved = rig.aim_media(media_w, next);
    moved.trigger_value = rig.cfg.input.trigger_release_threshold;
    rig.tick(moved);
    assert_eq!(rig.state.wrist.media_pressed, None);
    assert!(
        !rig.cmds
            .iter()
            .any(|c| matches!(*c, AppCommand::MediaControl(_)))
    );
    let mut press = rig.aim_media(media_w, uv_px(115.6, 98.0, 512.0, 116.0));
    press.trigger_value = 1.0;
    rig.tick(press);
    assert!(matches!(
        rig.state.wrist.media_pressed,
        Some(WristMediaHit::SeekBar(_))
    ));
    let mut drag = rig.aim_media(media_w, uv_px(396.4, 98.0, 512.0, 116.0));
    drag.trigger_value = 1.0;
    rig.tick(drag);
    drag.trigger_value = rig.cfg.input.trigger_release_threshold;
    rig.tick(drag);
    let ratio = rig
        .cmds
        .iter()
        .find_map(|c| match *c {
            AppCommand::MediaControl(MediaControlCmd::SeekRatio(r)) => Some(r),
            _ => None,
        })
        .expect("SeekRatio command");
    assert!((ratio - 0.8).abs() < 0.05, "ratio={ratio}");
    let mut hold = rig.aim_media(media_w, prev);
    hold.trigger_value = 1.0;
    rig.tick(hold);
    assert_eq!(rig.state.wrist.media_pressed, Some(WristMediaHit::Prev));
    let mut nan = hold;
    nan.trigger_value = f32::NAN;
    rig.tick(nan);
    assert_eq!(rig.state.wrist.media_pressed, None);
    assert!(
        !rig.cmds
            .iter()
            .any(|c| matches!(*c, AppCommand::MediaControl(_)))
    );
    let empty = rig.aim_media(media_w, uv_px(120.0, 40.0, 512.0, 116.0));
    for _ in 0..2 {
        rig.tick(empty);
        assert!(!rig.cmds.iter().any(|c| matches!(
            *c,
            AppCommand::TriggerHaptic {
                kind: HapticKind::HoverTick,
                ..
            }
        )));
    }
}

#[test]
fn media_empty_hover_and_hover_only_vs_press_only_redraws() {
    let mut rig = Rig::new();
    let media_w = rig.settle_media();
    let empty = rig.aim_media(media_w, uv_px(120.0, 40.0, 512.0, 116.0));
    rig.tick(empty);
    assert_eq!(
        (rig.state.wrist.media_hovered, rig.state.wrist.media_pressed),
        (None, None)
    );
    rig.tick(empty);
    assert_eq!(
        (rig.state.wrist.media_hovered, rig.state.wrist.media_pressed),
        (None, None)
    );
    assert!(!rig.cmds.contains(&AppCommand::RedrawWristMedia));
    assert!(!right_haptic(&rig.cmds, HapticKind::HoverTick));
    let mut hover_prev = rig.aim_media(media_w, uv_px(347.0, 44.0, 512.0, 116.0));
    hover_prev.trigger_value = 0.0;
    rig.tick(hover_prev);
    assert_eq!(rig.state.wrist.media_hovered, Some(WristMediaHit::Prev));
    assert_eq!(rig.state.wrist.media_pressed, None);
    assert!(rig.cmds.contains(&AppCommand::RedrawWristMedia));
    let mut press_prev = hover_prev;
    press_prev.trigger_value = 1.0;
    rig.tick(press_prev);
    assert_eq!(rig.state.wrist.media_hovered, Some(WristMediaHit::Prev));
    assert_eq!(rig.state.wrist.media_pressed, Some(WristMediaHit::Prev));
    assert!(rig.cmds.contains(&AppCommand::RedrawWristMedia));
    assert!(!right_haptic(&rig.cmds, HapticKind::HoverTick));
}

#[test]
fn track_media_state_single_field_changes_trigger_redraw() {
    let mut cfg = wrist_cfg_zero_offset();
    cfg.wrist.media_player_visible = true;
    let mut rig = Rig::with_cfg(cfg);
    let base = MediaTickState {
        generation: 1,
        has_session: true,
        is_playing: true,
        can_seek: true,
        position_secs: 10,
        duration_secs: 120,
    };
    rig.media = base;
    for _ in 0..20 {
        rig.tick(ray_missing_all());
    }
    assert!(rig.state.wrist.media_anim.overlay_visible);
    assert!(!rig.state.wrist.media_dirty && !rig.state.wrist.media_seek_only_dirty);
    let paused = MediaTickState {
        is_playing: false,
        ..base
    };
    rig.media = paused;
    rig.tick(ray_missing_all());
    assert!(
        rig.cmds.contains(&AppCommand::RedrawWristMedia) && !rig.state.wrist.media_seek_only_dirty
    );
    assert!(!rig.state.wrist.last_media.is_playing);
    let no_seek = MediaTickState {
        can_seek: false,
        ..paused
    };
    assert!(!rig.state.wrist.media_dirty && !rig.state.wrist.media_seek_only_dirty);
    rig.media = no_seek;
    rig.tick(ray_missing_all());
    assert!(
        rig.cmds.contains(&AppCommand::RedrawWristMedia) && !rig.state.wrist.media_seek_only_dirty
    );
    assert!(!rig.state.wrist.last_media.can_seek);
    let longer = MediaTickState {
        duration_secs: 180,
        ..no_seek
    };
    assert!(!rig.state.wrist.media_dirty && !rig.state.wrist.media_seek_only_dirty);
    rig.media = longer;
    rig.tick(ray_missing_all());
    assert!(
        rig.cmds.contains(&AppCommand::RedrawWristMedia) && !rig.state.wrist.media_seek_only_dirty
    );
    assert_eq!(rig.state.wrist.last_media.duration_secs, 180);
    let no_session = MediaTickState {
        has_session: false,
        ..longer
    };
    assert!(!rig.state.wrist.media_dirty && !rig.state.wrist.media_seek_only_dirty);
    rig.media = no_session;
    rig.tick(ray_missing_all());
    assert!(
        rig.cmds.contains(&AppCommand::RedrawWristMedia) && !rig.state.wrist.media_seek_only_dirty
    );
    assert!(!rig.state.wrist.last_media.has_session);
}

#[test]
fn seek_bar_drag_previews_live_and_commits_on_vertical_drift_release() {
    let mut rig = Rig::new();
    let media_w = rig.settle_media();
    rig.media = MediaTickState {
        generation: 1,
        has_session: true,
        is_playing: true,
        can_seek: true,
        position_secs: 10,
        duration_secs: 100,
    };
    rig.tick(ray_missing_all());

    let mut press = rig.aim_media(media_w, uv_px(115.6, 98.0, 512.0, 116.0));
    press.trigger_value = 1.0;
    rig.tick(press);
    assert!(matches!(
        rig.state.wrist.media_pressed,
        Some(WristMediaHit::SeekBar(r)) if (r - 0.2).abs() < 0.03
    ));

    // Drag horizontally to ~0.75 while staying on seek band: partial seek-only redraw.
    let mut drag = rig.aim_media(media_w, uv_px(373.0, 98.0, 512.0, 116.0));
    drag.trigger_value = 1.0;
    rig.tick(drag);
    assert!(matches!(
        rig.state.wrist.media_pressed,
        Some(WristMediaHit::SeekBar(r)) if (r - 0.75).abs() < 0.03
    ));
    assert!(rig.cmds.contains(&AppCommand::RedrawWristMedia));

    // Release even after drifting vertically above the seek strip (y=40).
    let mut release = rig.aim_media(media_w, uv_px(373.0, 40.0, 512.0, 116.0));
    release.trigger_value = rig.cfg.input.trigger_release_threshold;
    rig.tick(release);
    assert_eq!(rig.state.wrist.media_pressed, None);
    let ratio = rig
        .cmds
        .iter()
        .find_map(|c| match *c {
            AppCommand::MediaControl(MediaControlCmd::SeekRatio(r)) => Some(r),
            _ => None,
        })
        .expect("SeekRatio emitted despite vertical drift");
    assert!((ratio - 0.75).abs() < 0.03, "ratio={ratio}");
    assert!((rig.state.wrist.last_media.position_secs as i32 - 75).abs() <= 3);
}
