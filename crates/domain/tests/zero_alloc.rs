mod common;

use common::zero_alloc_sim::run_simulation;
use common::{dual_monitors, wrist_cfg_zero_offset, wrist_left_facing_hmd};
use domain::KeyboardLayoutKind::Us;
use domain::wrist::wrist_world_transform;
use domain::{AppState, FrameInput, new_command_buffer};

#[global_allocator]
static ALLOC: dhat::Alloc = dhat::Alloc;

#[test]
fn hot_path_zero_allocations_over_10000_ticks() {
    let mut cfg = wrist_cfg_zero_offset();
    cfg.keyboard.layout = Us;
    let mut state = AppState::new(cfg, dual_monitors());
    let mut cmds = new_command_buffer();
    common::ensure_window_zero(&mut state, &mut cmds);
    state.tick(&FrameInput::default(), &cfg, &mut cmds);
    let _profiler = dhat::Profiler::builder().testing().build();

    let left = wrist_left_facing_hmd();
    let wrist_world = wrist_world_transform(left.pose, &cfg.wrist);
    let fired = run_simulation(&cfg, &mut state, &mut cmds, left, wrist_world);

    let stats = dhat::HeapStats::get();
    dhat::assert_eq!(stats.total_blocks, 0);
    dhat::assert_eq!(stats.total_bytes, 0);
    assert!(fired.all_positive(), "{fired:?}");
}
