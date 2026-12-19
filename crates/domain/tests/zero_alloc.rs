mod common;

use common::bar_sim::{
    bar_sample, desktop_sample, lock_button_uv, monitor_button_uv, picker_row_uv,
};
use common::sim::{btn, clicking, d, flag, grab_sample, has_move, key, key_aim};
use common::{
    aim_at_wrist_button, dual_monitors, ray_missing_all, wrist_cfg_zero_offset,
    wrist_left_facing_hmd,
};
use domain::AppCommand::{
    MouseButton, MouseWheel, RedrawDesktopBar, ReleaseAllInputs, SaveConfigAsync,
    SetOverlayTransform, SwitchMonitor,
};
use domain::InteractionMode::{Grabbing, Hovering, Idle};
use domain::KeyboardLayoutKind::Us;
use domain::WristButtonAction::{self, AdjustOpacity, ToggleQuickSettings};
use domain::state::keyboard::StickyState;
use domain::wrist::wrist_world_transform;
use domain::{AppState, FrameInput, MouseBtn, OverlayId, new_command_buffer};
use glam::Vec2;

#[global_allocator]
static ALLOC: dhat::Alloc = dhat::Alloc;

const CLICK2_UV: Vec2 = Vec2::new(0.5 + 8.0 / 1919.0, 0.5);
const DRAG_UV: Vec2 = Vec2::new(0.3 + 60.0 / 1919.0, 0.3);

#[test]
fn hot_path_zero_allocations_over_10000_ticks() {
    let mut cfg = wrist_cfg_zero_offset();
    cfg.keyboard.layout = Us;
    let mut state = AppState::new(cfg, dual_monitors());
    let mut cmds = new_command_buffer();
    state.tick(&FrameInput::default(), &cfg, &mut cmds);
    let _profiler = dhat::Profiler::builder().testing().build();

    // 0 hover, 1 dbl, 2 drag, 3 right, 4 wheel, 5 grab, 6 sticky, 7 ime,
    // 8 wrist, 9 save, 10 hide, 11 monitor, 12 lock, 13 unlock,
    // 14 picker open, 15 monitor select.
    let mut fired = [0_usize; 16];
    let mut now_ms = 100_u64;
    let wrist_left = wrist_left_facing_hmd();
    let wrist_world = wrist_world_transform(wrist_left.pose, &cfg.wrist);
    let wa = |a: WristButtonAction, open: bool, v: f32| {
        let mut c = aim_at_wrist_button(wrist_world, &cfg, a, open);
        c.trigger_value = v;
        c
    };
    let lock_uv = lock_button_uv();
    let monitor_uv = monitor_button_uv();
    let row0_uv = picker_row_uv(0);

    for iter in 0..10_000_u64 {
        let phase = iter % 58;
        let right = match phase {
            0 => d(&state, Vec2::new(0.4, 0.5), 0.0),
            1 => d(&state, Vec2::new(0.5, 0.5), 0.9),
            2 => d(&state, Vec2::new(0.5, 0.5), 0.0),
            3 | 4 => d(&state, CLICK2_UV, 0.9),
            5 => d(&state, CLICK2_UV, 0.0),
            6 => d(&state, Vec2::new(0.3, 0.3), 0.9),
            7 => d(&state, DRAG_UV, 0.9),
            8 => d(&state, DRAG_UV, 0.0),
            9 => flag(d(&state, Vec2::new(0.5, 0.5), 0.9), 1),
            10 => d(&state, Vec2::new(0.5, 0.5), 0.0),
            11..=20 => flag(d(&state, Vec2::new(0.55, 0.5), 0.0), 2),
            21 => {
                let mut c = d(&state, Vec2::new(0.5, 0.5), 0.0);
                c.grab_pressed = true;
                c.stick = Vec2::new(0.0, 0.5);
                c
            }
            22 => grab_sample(true),
            23 => grab_sample(false),
            24 | 32 => flag(ray_missing_all(), 4),
            25 | 40 => ray_missing_all(),
            26 | 28 => key_aim(&state, "Shift", 0.9),
            27 | 29 => key_aim(&state, "Shift", 0.0),
            30 => key_aim(&state, "IME", 0.9),
            31 => key_aim(&state, "IME", 0.0),
            33 => wa(ToggleQuickSettings, false, 0.9),
            34 => wa(ToggleQuickSettings, false, 0.0),
            35 | 36 => {
                let delta = 1 - 2 * (state.config.display.opacity > 0.55) as i8;
                wa(
                    AdjustOpacity(delta),
                    true,
                    if phase == 35 { 0.9 } else { 0.0 },
                )
            }
            37 => wa(ToggleQuickSettings, true, 0.9),
            38 => wa(ToggleQuickSettings, true, 0.0),
            39 | 41 => flag(ray_missing_all(), 8),
            42 => flag(ray_missing_all(), 16),
            43 => bar_sample(&state, lock_uv, 0.0),
            44 => bar_sample(&state, lock_uv, 0.9),
            45 => bar_sample(&state, lock_uv, 0.0),
            46 => desktop_sample(&state, Vec2::new(0.5, 0.5), 0.9, true),
            47 => desktop_sample(&state, Vec2::new(0.5, 0.5), 0.0, false),
            48 => bar_sample(&state, lock_uv, 0.0),
            49 => bar_sample(&state, lock_uv, 0.9),
            50 => bar_sample(&state, lock_uv, 0.0),
            51 => bar_sample(&state, monitor_uv, 0.0),
            52 => bar_sample(&state, monitor_uv, 0.9),
            53 => bar_sample(&state, monitor_uv, 0.0),
            54 => bar_sample(&state, row0_uv, 0.0),
            55 => bar_sample(&state, row0_uv, 0.9),
            56 => bar_sample(&state, row0_uv, 0.0),
            57 => ray_missing_all(),
            _ => ray_missing_all(),
        };
        now_ms += 11;
        let input = FrameInput {
            now_ms,
            dt_secs: 1.0 / 90.0,
            left: wrist_left,
            right,
            ..Default::default()
        };
        state.tick(&input, &cfg, &mut cmds);

        fired[0] += usize::from(matches!(state.mode, Hovering { .. }) && has_move(&cmds));
        fired[3] += usize::from(cmds.contains(&btn(MouseBtn::Right, true)));
        fired[4] += usize::from(cmds.iter().any(|c| matches!(c, MouseWheel { .. })));
        fired[6] += usize::from(state.keyboard.shift.state == StickyState::Locked);
        fired[8] += usize::from(state.wrist.quick_settings_open);
        fired[9] += usize::from(cmds.contains(&SaveConfigAsync));
        fired[10] += usize::from(!state.desktop_visible && cmds.contains(&ReleaseAllInputs));
        fired[11] += usize::from(cmds.iter().any(|c| matches!(c, SwitchMonitor { .. })));
        match phase {
            1 => assert!(cmds.contains(&btn(MouseBtn::Left, true))),
            4 => {
                assert!(!has_move(&cmds) && clicking(&state, false));
                fired[1] += 1;
            }
            5 => assert!(cmds.contains(&btn(MouseBtn::Left, false))),
            7 => assert!(has_move(&cmds) && clicking(&state, true)),
            8 => {
                assert!(cmds.contains(&btn(MouseBtn::Left, false)));
                fired[2] += 1;
            }
            22 => {
                assert!(
                    matches!(state.mode, Grabbing { .. })
                        && cmds.iter().any(|c| matches!(
                            c,
                            SetOverlayTransform {
                                target: OverlayId::Desktop,
                                ..
                            }
                        ))
                );
                fired[5] += 1;
            }
            30 => {
                assert!(cmds.contains(&key(0x38, true)) && cmds.contains(&key(0x29, true)));
                fired[7] += 1;
            }
            32 => assert!(!state.keyboard_visible && cmds.contains(&key(0x2A, false))),
            38 => assert!(!state.wrist.quick_settings_open),
            41 => assert!(state.desktop_visible),
            45 => {
                assert!(state.is_interaction_locked());
                assert!(cmds.contains(&RedrawDesktopBar));
                fired[12] += 1;
            }
            46 => {
                assert_eq!(state.mode, Idle);
                assert!(!state.is_high_priority_active());
                assert!(!has_move(&cmds));
                assert!(!cmds.iter().any(|c| matches!(c, MouseButton { .. })));
            }
            50 => {
                assert!(!state.is_interaction_locked());
                assert!(cmds.contains(&RedrawDesktopBar));
                fired[13] += 1;
            }
            53 => {
                assert!(state.desktop_bar.picker_open);
                assert!(cmds.contains(&RedrawDesktopBar));
                fired[14] += 1;
            }
            56 => {
                assert!(cmds.contains(&SwitchMonitor { index: 0 }));
                assert_eq!(state.current_monitor_idx, 0);
                assert!(!state.desktop_bar.picker_open);
                assert!(cmds.contains(&RedrawDesktopBar));
                fired[15] += 1;
            }
            _ => {}
        }
    }

    let stats = dhat::HeapStats::get();
    dhat::assert_eq!(stats.total_blocks, 0);
    dhat::assert_eq!(stats.total_bytes, 0);
    assert!(fired.iter().all(|&n| n > 0));
}
