mod common;

use common::{
    aim_at_keyboard_key, aim_at_wrist_button, dual_monitors, ray_aimed_at_desktop, ray_missing_all,
    wrist_cfg_zero_offset, wrist_left_facing_hmd,
};
use domain::AppCommand::{
    self, KeyScanCode, MouseButton, MouseWheel, MoveMouseAbs, ReleaseAllInputs, SaveConfigAsync,
    SetOverlayTransform, SwitchMonitor,
};
use domain::InteractionMode::{ClickingOrDragging, Grabbing, Hovering};
use domain::KeyboardLayoutKind::Us;
use domain::WristButtonAction::{self, AdjustOpacity, ToggleQuickSettings};
use domain::state::keyboard::StickyState;
use domain::wrist::wrist_world_transform;
use domain::{AppState, ControllerSample, FrameInput, MouseBtn, OverlayId, new_command_buffer};
use glam::{Affine3A, Vec2, Vec3};

#[global_allocator]
static ALLOC: dhat::Alloc = dhat::Alloc;

const CLICK2_UV: Vec2 = Vec2::new(0.5 + 8.0 / 1919.0, 0.5);
const DRAG_UV: Vec2 = Vec2::new(0.3 + 60.0 / 1919.0, 0.3);

fn d(state: &AppState, uv: Vec2, v: f32) -> ControllerSample {
    let mut c = ray_aimed_at_desktop(state, uv);
    c.trigger_value = v;
    c
}

fn key_aim(state: &AppState, label: &str, v: f32) -> ControllerSample {
    let mut c = aim_at_keyboard_key(state, Us, label);
    c.trigger_value = v;
    c
}

fn flag(mut c: ControllerSample, bits: u8) -> ControllerSample {
    c.right_click_mod = (bits & 1) != 0;
    c.stick = if (bits & 2) != 0 {
        Vec2::new(0.0, 1.0)
    } else {
        c.stick
    };
    c.toggle_keyboard = (bits & 4) != 0;
    c.toggle_overlay = (bits & 8) != 0;
    c.switch_monitor = (bits & 16) != 0;
    c
}

fn grab_sample(pressed: bool) -> ControllerSample {
    ControllerSample {
        valid: true,
        pose: Affine3A::from_translation(Vec3::new(0.4, 0.1, 0.2)),
        grab_pressed: pressed,
        stick: Vec2::new(0.0, 0.5),
        ..Default::default()
    }
}

fn btn(button: MouseBtn, pressed: bool) -> AppCommand {
    MouseButton { button, pressed }
}

fn key(scancode: u16, pressed: bool) -> AppCommand {
    KeyScanCode {
        scancode,
        extended: false,
        pressed,
    }
}

fn has_move(cmds: &[AppCommand]) -> bool {
    cmds.iter().any(|c| matches!(c, MoveMouseAbs { .. }))
}

fn clicking(state: &AppState, dragging: bool) -> bool {
    matches!(state.mode, ClickingOrDragging { is_dragging, .. } if is_dragging == dragging)
}

#[test]
fn hot_path_zero_allocations_over_10000_ticks() {
    let mut cfg = wrist_cfg_zero_offset();
    cfg.keyboard.layout = Us;
    let mut state = AppState::new(cfg, dual_monitors());
    let mut cmds = new_command_buffer();
    state.tick(&FrameInput::default(), &cfg, &mut cmds);
    let _profiler = dhat::Profiler::builder().testing().build();

    // 0 hover, 1 dbl, 2 drag, 3 right, 4 wheel, 5 grab, 6 sticky, 7 ime,
    // 8 wrist, 9 save, 10 hide, 11 monitor
    let mut fired = [0_usize; 12];
    let mut now_ms = 100_u64;
    let wrist_left = wrist_left_facing_hmd();
    let wrist_world = wrist_world_transform(wrist_left.pose, &cfg.wrist);
    let wa = |a: WristButtonAction, open: bool, v: f32| {
        let mut c = aim_at_wrist_button(wrist_world, &cfg, a, open);
        c.trigger_value = v;
        c
    };

    for iter in 0..10_000_u64 {
        let phase = iter % 43;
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
            21 | 22 => grab_sample(true),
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
            _ => {}
        }
    }

    let stats = dhat::HeapStats::get();
    dhat::assert_eq!(stats.total_blocks, 0);
    dhat::assert_eq!(stats.total_bytes, 0);
    assert!(fired.iter().all(|&n| n > 0));
}
