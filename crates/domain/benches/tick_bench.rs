use std::hint::black_box;

use criterion::{Criterion, criterion_group, criterion_main};
use domain::{
    AppConfig, AppState, ControllerSample, FrameInput, MonitorLayout, MonitorRect,
    new_command_buffer,
};
use glam::{Affine3A, Vec3};

fn sample_layout() -> MonitorLayout {
    MonitorLayout::from_monitors(&[MonitorRect {
        left: 0,
        top: 0,
        width: 1920,
        height: 1080,
        is_primary: true,
    }])
}

fn bench_domain_tick(c: &mut Criterion) {
    let cfg = AppConfig::default();
    let mut state = AppState::new(cfg, sample_layout());
    let mut cmds = new_command_buffer();
    let init_input = FrameInput {
        now_ms: 0,
        dt_secs: 1.0 / 90.0,
        hmd_pose: Affine3A::IDENTITY,
        ..Default::default()
    };
    state.tick(&init_input, &cfg, &mut cmds);

    let mut tick_ms = 11_u64;
    let mut step = 0_u32;
    c.bench_function("domain::AppState::tick (hover + pointer)", |b| {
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

criterion_group!(benches, bench_domain_tick);
criterion_main!(benches);
