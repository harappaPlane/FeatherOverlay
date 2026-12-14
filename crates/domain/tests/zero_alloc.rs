use domain::wrist::{LAUNCHER_BUTTONS, wrist_world_transform};
use domain::{
    AppConfig, AppState, ControllerSample, DeviceBattery, FrameInput, KeyboardLayout,
    KeyboardLayoutKind, MonitorLayout, MonitorRect, WristButtonAction, new_command_buffer,
};
use glam::{Affine3A, Vec2, Vec3};

#[global_allocator]
static ALLOC: dhat::Alloc = dhat::Alloc;

fn aim_desktop(state: &AppState, uv: Vec2) -> ControllerSample {
    let (w, h) = state.desktop_dimensions();
    let p = state
        .desktop_pose
        .transform_point3(Vec3::new((uv.x - 0.5) * w, (0.5 - uv.y) * h, 1.0));
    ControllerSample {
        valid: true,
        pose: Affine3A::from_translation(p),
        ..Default::default()
    }
}

fn aim_key(state: &AppState, kind: KeyboardLayoutKind, label: &str) -> ControllerSample {
    let layout = KeyboardLayout::for_kind(kind);
    let key = layout.keys().iter().find(|k| k.label == label).unwrap();
    let uv = Vec2::new((key.u_min + key.u_max) * 0.5, (key.v_min + key.v_max) * 0.5);
    let w = state.config.keyboard.width_meters;
    let h = w / domain::keyboard_layout::KEYBOARD_ASPECT_RATIO;
    let (_, rot, _) = state.keyboard_pose.to_scale_rotation_translation();
    let pos =
        state
            .keyboard_pose
            .transform_point3(Vec3::new((uv.x - 0.5) * w, (0.5 - uv.y) * h, 0.5));
    ControllerSample {
        valid: true,
        pose: Affine3A::from_rotation_translation(rot, pos),
        ..Default::default()
    }
}

fn aim_wrist(wrist_world: Affine3A, cfg: &AppConfig) -> ControllerSample {
    let btn = LAUNCHER_BUTTONS
        .iter()
        .find(|b| b.action == WristButtonAction::ToggleQuickSettings)
        .unwrap();
    let uv = Vec2::new((btn.u_min + btn.u_max) * 0.5, (btn.v_min + btn.v_max) * 0.5);
    let w = cfg.wrist.width_meters;
    let h = w / domain::WRIST_ASPECT_RATIO;
    let (_, rot, _) = wrist_world.to_scale_rotation_translation();
    let pos = wrist_world.transform_point3(Vec3::new((uv.x - 0.5) * w, (0.5 - uv.y) * h, 0.3));
    ControllerSample {
        valid: true,
        pose: Affine3A::from_rotation_translation(rot, pos),
        ..Default::default()
    }
}

#[test]
fn hot_path_zero_allocations_over_10000_ticks() {
    let mut cfg = AppConfig::default();
    cfg.wrist.offset_x = 0.0;
    cfg.wrist.offset_y = 0.0;
    cfg.wrist.offset_z = 0.0;
    cfg.wrist.rotation_x_deg = 0.0;

    let layout = MonitorLayout::from_monitors(&[
        MonitorRect {
            left: 0,
            top: 0,
            width: 1920,
            height: 1080,
            is_primary: true,
        },
        MonitorRect {
            left: -1920,
            top: 0,
            width: 1920,
            height: 1080,
            is_primary: false,
        },
    ]);
    let mut state = AppState::new(cfg, layout);
    let mut cmds = new_command_buffer();

    // Warm-up tick
    state.tick(&FrameInput::default(), &cfg, &mut cmds);

    let _profiler = dhat::Profiler::builder().testing().build();

    let mut now_ms = 100_u64;
    let wrist_left = ControllerSample {
        valid: true,
        pose: Affine3A::from_translation(Vec3::new(0.0, 0.0, -0.4)),
        ..Default::default()
    };
    let wrist_world = wrist_world_transform(wrist_left.pose, &cfg.wrist);

    for iter in 0..10_000_u64 {
        let phase = iter % 20;
        let mut right = match phase {
            0..=2 => aim_desktop(&state, Vec2::new(0.4 + 0.05 * phase as f32, 0.5)),
            3 => {
                let mut c = aim_desktop(&state, Vec2::new(0.5, 0.5));
                c.trigger_value = 0.9;
                c
            }
            4 => {
                let mut c = aim_desktop(&state, Vec2::new(0.55, 0.55));
                c.trigger_value = 0.85;
                c
            }
            5 => aim_desktop(&state, Vec2::new(0.5, 0.5)),
            6 => {
                // Double-click snap candidate
                let mut c = aim_desktop(&state, Vec2::new(0.502, 0.5));
                c.trigger_value = 0.9;
                c
            }
            7 => {
                // Right click + scroll
                let mut c = aim_desktop(&state, Vec2::new(0.5, 0.5));
                c.right_click_mod = true;
                c.trigger_value = 0.9;
                c
            }
            8 => {
                let mut c = aim_desktop(&state, Vec2::new(0.5, 0.5));
                c.stick.y = 0.8;
                c
            }
            9..=10 => ControllerSample {
                valid: true,
                pose: Affine3A::from_translation(Vec3::new(0.0, 0.0, 0.2)),
                grab_pressed: true,
                stick: Vec2::new(0.0, 0.5),
                ..Default::default()
            },
            11 => ControllerSample {
                valid: true,
                toggle_keyboard: true,
                ..Default::default()
            },
            12 => {
                let mut c = aim_key(&state, cfg.keyboard.layout, "Shift");
                c.trigger_value = 0.9;
                c
            }
            13 => aim_key(&state, cfg.keyboard.layout, "Shift"),
            14 => {
                let mut c = aim_key(&state, cfg.keyboard.layout, "a");
                c.trigger_value = 0.9;
                c
            }
            15 => aim_key(&state, cfg.keyboard.layout, "a"),
            16 => ControllerSample {
                valid: true,
                toggle_keyboard: true,
                ..Default::default()
            },
            17..=18 => {
                let mut c = aim_wrist(wrist_world, &cfg);
                if phase == 17 {
                    c.trigger_value = 0.9;
                }
                c
            }
            _ => ControllerSample {
                valid: true,
                switch_monitor: true,
                ..Default::default()
            },
        };
        if phase == 19 {
            right.reset_overlay_pose = true;
        }
        let left = if matches!(phase, 17 | 18) {
            wrist_left
        } else {
            ControllerSample::default()
        };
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
