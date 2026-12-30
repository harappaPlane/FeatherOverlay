use domain::AppCommand::{
    AttachWindowMonitor, MouseButton, MouseWheel, RedrawDesktopBar, ReleaseAllInputs,
    SetOverlayTransform,
};
use domain::InteractionMode::{Grabbing, Hovering, Idle};
use domain::state::keyboard::StickyState;
use domain::{AppConfig, AppState, CommandBuffer, ControllerSample, MouseBtn, OverlayId};

use super::bar_sim::{bar_button_uv_for, bar_sample, desktop_sample, monitor_switch_button_uv};
use super::ray_missing_all;
use super::sim::{btn, clicking, d, flag, grab_sample, has_move, key, key_aim};
use super::zero_alloc_sim::Fired;

const CLICK2_UV: glam::Vec2 = glam::Vec2::new(0.5 + 8.0 / 1919.0, 0.5);
const DRAG_UV: glam::Vec2 = glam::Vec2::new(0.3 + 60.0 / 1919.0, 0.3);

#[allow(clippy::too_many_arguments)]
pub(super) fn run_base(
    cfg: &AppConfig,
    state: &mut AppState,
    cmds: &mut CommandBuffer,
    wrist_left: ControllerSample,
    _wrist_world: glam::Affine3A,
    now_ms: &mut u64,
    fired: &mut Fired,
) {
    let (lock_uv, settings_uv, mon_uv) = (
        bar_button_uv_for(domain::DesktopBarAction::ToggleLock, 2),
        bar_button_uv_for(domain::DesktopBarAction::ToggleSettings, 2),
        monitor_switch_button_uv(),
    );

    for iter in 0..3_000_u64 {
        let phase = iter % 62;
        let right = match phase {
            0 => d(state, glam::Vec2::new(0.4, 0.5), 0.0),
            1 => d(state, glam::Vec2::new(0.5, 0.5), 0.9),
            2 => d(state, glam::Vec2::new(0.5, 0.5), 0.0),
            3 | 4 => d(state, CLICK2_UV, 0.9),
            5 => d(state, CLICK2_UV, 0.0),
            6 => d(state, glam::Vec2::new(0.3, 0.3), 0.9),
            7 => d(state, DRAG_UV, 0.9),
            8 => d(state, DRAG_UV, 0.0),
            9 => flag(d(state, glam::Vec2::new(0.5, 0.5), 0.9), 1),
            10 => d(state, glam::Vec2::new(0.5, 0.5), 0.0),
            11..=20 => flag(d(state, glam::Vec2::new(0.55, 0.5), 0.0), 3),
            21 => {
                let mut c = d(state, glam::Vec2::new(0.5, 0.5), 0.0);
                (c.grab_pressed, c.stick) = (true, glam::Vec2::new(0.0, 0.5));
                c
            }
            22 => grab_sample(true),
            23 => grab_sample(false),
            24 | 32 => flag(ray_missing_all(), 4),
            25 => ray_missing_all(),
            26 | 28 => key_aim(state, "Shift", 0.9),
            27 | 29 => key_aim(state, "Shift", 0.0),
            30 => key_aim(state, "IME", 0.9),
            31 => key_aim(state, "IME", 0.0),
            43 | 45 => flag(ray_missing_all(), 8),
            46 => flag(ray_missing_all(), 16),
            47 | 52 => bar_sample(state, 0, lock_uv, 0.0),
            48 | 53 => bar_sample(state, 0, lock_uv, 0.9),
            49 | 54 => bar_sample(state, 0, lock_uv, 0.0),
            50 => desktop_sample(state, glam::Vec2::new(0.5, 0.5), 0.9, true),
            51 => desktop_sample(state, glam::Vec2::new(0.5, 0.5), 0.0, false),
            55 => bar_sample(state, 0, settings_uv, 0.0),
            56 => bar_sample(state, 0, settings_uv, 0.9),
            57 => bar_sample(state, 0, settings_uv, 0.0),
            58 => bar_sample(state, 0, mon_uv, 0.0),
            59 => bar_sample(state, 0, mon_uv, 0.9),
            60 => bar_sample(state, 0, mon_uv, 0.0),
            _ => ray_missing_all(),
        };
        *now_ms += 11;
        let input = domain::FrameInput {
            now_ms: *now_ms,
            dt_secs: 1.0 / 90.0,
            left: wrist_left,
            right,
            ..Default::default()
        };
        state.tick(&input, cfg, cmds);

        fired.base[0] += usize::from(matches!(state.mode, Hovering { .. }) && has_move(cmds));
        fired.base[3] += usize::from(cmds.contains(&btn(MouseBtn::Right, true)));
        fired.base[4] += usize::from(cmds.iter().any(|c| matches!(c, MouseWheel { .. })));
        fired.base[6] += usize::from(state.keyboard.shift.state == StickyState::Locked);
        fired.base[10] += usize::from(!state.desktop_visible && cmds.contains(&ReleaseAllInputs));
        fired.base[11] += usize::from(cmds.iter().any(|c| matches!(c, AttachWindowMonitor { .. })));
        match phase {
            1 => assert!(cmds.contains(&btn(MouseBtn::Left, true))),
            4 => {
                assert!(!has_move(cmds) && clicking(state, false));
                fired.base[1] += 1;
            }
            5 => assert!(cmds.contains(&btn(MouseBtn::Left, false))),
            7 => assert!(has_move(cmds) && clicking(state, true)),
            8 => {
                assert!(cmds.contains(&btn(MouseBtn::Left, false)));
                fired.base[2] += 1;
            }
            22 => {
                let moved = cmds.iter().any(|c| {
                    matches!(
                        c,
                        SetOverlayTransform {
                            target: OverlayId::Desktop(0),
                            ..
                        }
                    )
                });
                assert!(matches!(state.mode, Grabbing { .. }) && moved);
                fired.base[5] += 1;
            }
            30 => {
                assert!(cmds.contains(&key(0x38, true)) && cmds.contains(&key(0x29, true)));
                fired.base[7] += 1;
            }
            32 => assert!(!state.keyboard_visible && cmds.contains(&key(0x2A, false))),
            43 => assert!(!state.desktop_visible && cmds.contains(&ReleaseAllInputs)),
            45 => assert!(state.desktop_visible),
            49 => {
                assert!(state.is_window_locked(0) && cmds.contains(&RedrawDesktopBar(0)));
                fired.base[12] += 1;
            }
            50 => {
                assert_eq!(state.mode, Idle);
                assert!(!state.is_high_priority_active() && !has_move(cmds));
                assert!(!cmds.iter().any(|c| matches!(c, MouseButton { .. })));
            }
            54 => {
                assert!(!state.is_window_locked(0) && cmds.contains(&RedrawDesktopBar(0)));
                fired.base[13] += 1;
            }
            57 => {
                assert!(state.is_settings_open(0) && cmds.contains(&RedrawDesktopBar(0)));
                fired.base[14] += 1;
            }
            60 => {
                assert!(
                    cmds.iter()
                        .any(|c| matches!(c, AttachWindowMonitor { window_id: 0, .. }))
                );
                assert!(state.is_settings_open(0) && cmds.contains(&RedrawDesktopBar(0)));
                fired.base[15] += 1;
            }
            61 => state.popover = domain::DesktopBarPopover::None,
            _ => {}
        }
    }
}
