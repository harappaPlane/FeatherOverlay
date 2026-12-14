mod common;

use common::{
    aim_at_keyboard_key, aim_at_wrist_button, dual_monitors, ray_aimed_at_desktop, ray_missing_all,
    wrist_cfg_zero_offset, wrist_left_facing_hmd,
};
use domain::wrist::wrist_world_transform;
use domain::{
    AppState, ControllerSample, DeviceBattery, FrameInput, WristButtonAction, new_command_buffer,
};
use glam::{Affine3A, Vec2, Vec3};

#[global_allocator]
static ALLOC: dhat::Alloc = dhat::Alloc;

#[test]
fn hot_path_zero_allocations_over_10000_ticks() {
    let mut cfg = wrist_cfg_zero_offset();
    let mut state = AppState::new(cfg, dual_monitors());
    let mut cmds = new_command_buffer();

    // Warm-up tick
    state.tick(&FrameInput::default(), &cfg, &mut cmds);

    let _profiler = dhat::Profiler::builder().testing().build();

    let mut now_ms = 100_u64;
    let wrist_left = wrist_left_facing_hmd();
    let wrist_world = wrist_world_transform(wrist_left.pose, &cfg.wrist);

    for iter in 0..10_000_u64 {
        let phase = iter % 24;
        if phase == 18 {
            cfg.keyboard.width_meters = if iter % 48 == 18 { 0.95 } else { 0.90 };
            cfg.keyboard.tilt_degrees = if iter % 48 == 18 { 30.0 } else { 25.0 };
            cfg.wrist.width_meters = if iter % 48 == 18 { 0.14 } else { 0.12 };
        }
        if phase == 22 {
            state.select_monitor(((iter / 24) % 2) as usize);
        }
        let mut right = match phase {
            0..=1 => ray_aimed_at_desktop(&state, Vec2::new(0.4 + 0.05 * phase as f32, 0.5)),
            2 => {
                // Pull trigger in empty space before entering desktop (rising-edge guard)
                let mut c = ray_missing_all();
                c.trigger_value = 0.9;
                c
            }
            3 => {
                let mut c = ray_aimed_at_desktop(&state, Vec2::new(0.5, 0.5));
                c.trigger_value = 0.9;
                c
            }
            4 => ray_aimed_at_desktop(&state, Vec2::new(0.5, 0.5)),
            5 => {
                let mut c = ray_aimed_at_desktop(&state, Vec2::new(0.5, 0.5));
                c.trigger_value = 0.9;
                c
            }
            6 => {
                let mut c = ray_aimed_at_desktop(&state, Vec2::new(0.55, 0.55));
                c.trigger_value = 0.85;
                c
            }
            7 => ray_aimed_at_desktop(&state, Vec2::new(0.5, 0.5)),
            8 => {
                let mut c = ray_aimed_at_desktop(&state, Vec2::new(0.502, 0.5));
                c.trigger_value = 0.9;
                c
            }
            9 => ray_aimed_at_desktop(&state, Vec2::new(0.5, 0.5)),
            10 => {
                let mut c = ray_aimed_at_desktop(&state, Vec2::new(0.5, 0.5));
                c.right_click_mod = true;
                c.trigger_value = 0.9;
                c
            }
            11 => {
                let mut c = ray_aimed_at_desktop(&state, Vec2::new(0.5, 0.5));
                c.stick.y = 0.8;
                c
            }
            12..=13 => ControllerSample {
                valid: true,
                pose: Affine3A::from_translation(Vec3::new(0.0, 0.0, 0.2)),
                grab_pressed: true,
                stick: Vec2::new(0.0, 0.5),
                ..Default::default()
            },
            14 => ControllerSample {
                valid: true,
                toggle_keyboard: true,
                ..Default::default()
            },
            15 => {
                let mut c = aim_at_keyboard_key(&state, cfg.keyboard.layout, "Shift");
                c.trigger_value = 0.9;
                c
            }
            16 => aim_at_keyboard_key(&state, cfg.keyboard.layout, "Shift"),
            17 => {
                let mut c = aim_at_keyboard_key(&state, cfg.keyboard.layout, "a");
                c.trigger_value = 0.9;
                c
            }
            18 => {
                // Slide off 'a' onto 's' while held (Normal redraw path)
                let mut c = aim_at_keyboard_key(&state, cfg.keyboard.layout, "s");
                c.trigger_value = 0.9;
                c
            }
            19 => ControllerSample {
                valid: true,
                toggle_keyboard: true,
                ..Default::default()
            },
            20 => {
                let mut c = aim_at_wrist_button(
                    wrist_world,
                    &cfg,
                    WristButtonAction::ToggleQuickSettings,
                    state.wrist.quick_settings_open,
                );
                c.trigger_value = 0.9;
                c
            }
            21 => ray_missing_all(), // Leave wrist while visible (clear_wrist_interaction)
            22 => ray_aimed_at_desktop(&state, Vec2::new(0.5, 0.5)),
            _ => ControllerSample {
                valid: true,
                switch_monitor: true,
                reset_overlay_pose: true,
                ..Default::default()
            },
        };
        let left = if matches!(phase, 18 | 20 | 21) {
            wrist_left
        } else {
            ControllerSample::default()
        };
        if phase == 21 {
            right.trigger_value = 0.0;
        }
        let mut batteries = [DeviceBattery::default(); 8];
        batteries[0] = DeviceBattery {
            present: true,
            level: ((iter % 100) as f32) * 0.01,
            is_charging: iter % 2 == 0,
        };
        now_ms += 11;
        let input = FrameInput {
            now_ms,
            dt_secs: 1.0 / 90.0,
            hmd_pose: Affine3A::IDENTITY,
            left,
            right,
            batteries,
        };
        state.tick(&input, &cfg, &mut cmds);
    }

    let stats = dhat::HeapStats::get();
    dhat::assert_eq!(stats.total_blocks, 0);
    dhat::assert_eq!(stats.total_bytes, 0);
}
