use crate::common;

use common::{
    ray_missing_all, single_monitor, wrist_cfg_zero_offset, wrist_frame, wrist_left_facing_hmd,
};
use domain::{AppCommand, AppState, FrameInput, MediaTickState, new_command_buffer};

#[test]
fn media_tick_state_drives_full_vs_seek_only_dirty_flags() {
    let cfg = wrist_cfg_zero_offset();
    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
    let left = wrist_left_facing_hmd();
    state.tick(&wrist_frame(100, left, ray_missing_all()), &cfg, &mut cmds);
    assert!(state.wrist.visible);

    // Phase 1: keep media overlay closed so flush does not clear dirty flags.
    let mut tick = |state: &mut AppState, now: u64, media: MediaTickState| {
        let input = FrameInput {
            now_ms: now,
            dt_secs: 1.0 / 90.0,
            left,
            right: ray_missing_all(),
            media,
            ..Default::default()
        };
        state.tick(&input, &cfg, &mut cmds);
        (
            state.wrist.media_dirty,
            state.wrist.media_seek_only_dirty,
            cmds.contains(&AppCommand::RedrawWristMedia),
        )
    };
    let base = MediaTickState {
        generation: 1,
        has_session: true,
        is_playing: true,
        can_seek: true,
        position_secs: 10,
        duration_secs: 120,
    };
    let (full, seek, cmd) = tick(&mut state, 110, base);
    assert!(full && !seek && !cmd, "initial media sets full dirty");
    state.wrist.media_dirty = false;
    let (full, seek, cmd) = tick(&mut state, 121, base);
    assert!(!full && !seek && !cmd, "unchanged media stays quiet");

    let pos_changed = MediaTickState {
        position_secs: 11,
        ..base
    };
    let (full, seek, cmd) = tick(&mut state, 132, pos_changed);
    assert!(!full && seek && !cmd, "playing position sets seek-only");
    state.wrist.media_seek_only_dirty = false;

    let gen_changed = MediaTickState {
        generation: 2,
        ..pos_changed
    };
    let (full, seek, cmd) = tick(&mut state, 154, gen_changed);
    assert!(full && !seek && !cmd, "generation sets full dirty");
    state.wrist.media_dirty = false;

    let paused = MediaTickState {
        generation: 3,
        is_playing: false,
        ..gen_changed
    };
    let (full, seek, cmd) = tick(&mut state, 165, paused);
    assert!(full && !seek && !cmd, "playback state sets full dirty");
    state.wrist.media_dirty = false;

    let paused_pos = MediaTickState {
        position_secs: 12,
        ..paused
    };
    let (full, seek, cmd) = tick(&mut state, 176, paused_pos);
    assert!(
        !full && seek && !cmd,
        "paused seek position change must set seek-only dirty"
    );
    state.wrist.media_seek_only_dirty = false;
    let (full, seek, cmd) = tick(&mut state, 180, paused_pos);
    assert!(
        !full && !seek && !cmd,
        "unchanged paused position stays quiet"
    );

    // Phase 2: once open & visible, media updates emit RedrawWristMedia and clear flags.
    state.wrist.media_open = true;
    state.wrist.media_anim.progress = 1.0;
    state.wrist.media_anim.target_open = true;
    state.wrist.media_anim.overlay_visible = true;
    state.wrist.media_anim.last_alpha_sent = 1.0;
    let next_gen = MediaTickState {
        generation: 4,
        is_playing: true,
        position_secs: 1,
        ..paused_pos
    };
    let (full, seek, cmd) = tick(&mut state, 187, next_gen);
    assert!(
        cmd && !full && !seek,
        "visible media flushes RedrawWristMedia"
    );
    let (full, seek, cmd) = tick(&mut state, 198, next_gen);
    assert!(!cmd && !full && !seek, "steady visible media stays quiet");
    let next_pos = MediaTickState {
        position_secs: 2,
        ..next_gen
    };
    let (full, seek, cmd) = tick(&mut state, 209, next_pos);
    assert!(
        cmd && !full && !seek,
        "visible seek tick flushes RedrawWristMedia"
    );
}
