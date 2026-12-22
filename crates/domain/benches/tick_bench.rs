use std::hint::black_box;

use criterion::{Criterion, criterion_group, criterion_main};
use domain::{
    AppConfig, AppState, ControllerSample, FrameInput, MonitorLayout, MonitorRect,
    new_command_buffer,
};
use glam::{Affine3A, EulerRot, Quat, Vec3};

fn sample_layout() -> MonitorLayout {
    MonitorLayout::from_monitors(&[
        MonitorRect {
            left: 0,
            top: 0,
            width: 1920,
            height: 1080,
            is_primary: true,
        },
        MonitorRect {
            left: 1920,
            top: 0,
            width: 1920,
            height: 1080,
            is_primary: false,
        },
    ])
}

fn bench_domain_tick(c: &mut Criterion) {
    let cfg = AppConfig::default();

    // 1. 0-window startup / idle state
    {
        let mut state = AppState::new(cfg, sample_layout());
        let mut cmds = new_command_buffer();
        let mut tick_ms = 11_u64;
        c.bench_function("domain::AppState::tick (0-win idle)", |b| {
            b.iter(|| {
                tick_ms = tick_ms.wrapping_add(11);
                let input = FrameInput {
                    now_ms: tick_ms,
                    dt_secs: 1.0 / 90.0,
                    hmd_pose: Affine3A::IDENTITY,
                    ..Default::default()
                };
                state.tick(black_box(&input), black_box(&cfg), &mut cmds);
                black_box(cmds.len())
            });
        });
    }

    // 2. Active 1-window hover + pointer move
    {
        let mut state = AppState::new(cfg, sample_layout());
        let mut cmds = new_command_buffer();
        let _ = state.add_window(Affine3A::IDENTITY, &mut cmds);
        let mut tick_ms = 11_u64;
        let mut step = 0_u32;
        c.bench_function("domain::AppState::tick (1-win hover + pointer)", |b| {
            b.iter(|| {
                step = step.wrapping_add(1);
                tick_ms = tick_ms.wrapping_add(11);
                let x = ((step & 0x3f) as f32 - 32.0) * 0.005;
                let right = ControllerSample {
                    valid: true,
                    pose: Affine3A::from_translation(Vec3::new(x, 0.0, 0.0)),
                    ..Default::default()
                };
                let input = FrameInput {
                    now_ms: tick_ms,
                    dt_secs: 1.0 / 90.0,
                    hmd_pose: Affine3A::IDENTITY,
                    right,
                    ..Default::default()
                };
                state.tick(black_box(&input), black_box(&cfg), &mut cmds);
                black_box(cmds.len())
            });
        });
    }

    // 3. Active 3-window (1 locked) + visible wrist watch
    {
        let mut state = AppState::new(cfg, sample_layout());
        let mut cmds = new_command_buffer();
        let _ = state.add_window(Affine3A::IDENTITY, &mut cmds);
        let w1 = state.add_window(Affine3A::IDENTITY, &mut cmds).unwrap();
        let _ = state.add_window(Affine3A::IDENTITY, &mut cmds);
        if let Some(win) = state.window_mut(w1) {
            win.locked = true;
        }
        let wrist_rot = Quat::from_euler(EulerRot::YXZ, 0.0, 80.0_f32.to_radians(), 0.0);
        let left = ControllerSample {
            valid: true,
            pose: Affine3A::from_rotation_translation(wrist_rot, Vec3::new(-0.2, -0.1, -0.4)),
            ..Default::default()
        };
        let mut tick_ms = 11_u64;
        let mut step = 0_u32;
        c.bench_function("domain::AppState::tick (3-win 1-locked + wrist)", |b| {
            b.iter(|| {
                step = step.wrapping_add(1);
                tick_ms = tick_ms.wrapping_add(11);
                let x = ((step & 0x3f) as f32 - 32.0) * 0.005;
                let right = ControllerSample {
                    valid: true,
                    pose: Affine3A::from_translation(Vec3::new(x, 0.0, 0.0)),
                    ..Default::default()
                };
                let input = FrameInput {
                    now_ms: tick_ms,
                    dt_secs: 1.0 / 90.0,
                    hmd_pose: Affine3A::IDENTITY,
                    left,
                    right,
                    ..Default::default()
                };
                state.tick(black_box(&input), black_box(&cfg), &mut cmds);
                black_box(cmds.len())
            });
        });
    }
}

criterion_group!(benches, bench_domain_tick);
criterion_main!(benches);
