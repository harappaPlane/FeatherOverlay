use app::{
    ExecCmdBucket, ExecTiming, PERF_PHASE_COUNT, PerfBreakdown, PerfPhase, SPIKE_THRESHOLD_NS,
    TickPhaseNanos, classify_exec_cmd,
};
use domain::{
    AppCommand, DeviceRole, Hand, HapticKind, KeyVisualState, KeyboardLayoutKind, KeyboardSize,
    LaserVisual, MediaControlCmd, MouseBtn, OverlayId,
};
use glam::Affine3A;

#[test]
fn empty_perf_breakdown_returns_none_report() {
    let perf = PerfBreakdown::new();
    assert_eq!(perf.format_report(), None);

    let boxed = PerfBreakdown::new_boxed();
    assert_eq!(boxed.format_report(), None);
}

#[test]
fn format_report_contains_header_and_all_phase_labels() {
    let mut perf = PerfBreakdown::new();
    for i in 1..=10u64 {
        let mut phases_ns = [0u64; PERF_PHASE_COUNT];
        phases_ns[PerfPhase::Events as usize] = i * 1_000;
        phases_ns[PerfPhase::Battery as usize] = i * 2_000;
        phases_ns[PerfPhase::VrInput as usize] = i * 10_000;
        phases_ns[PerfPhase::Domain as usize] = i * 3_000;
        phases_ns[PerfPhase::Exec as usize] = i * 20_000;
        phases_ns[PerfPhase::Submit as usize] = i * 15_000;
        phases_ns[PerfPhase::Monitors as usize] = i * 4_000;
        perf.record(&TickPhaseNanos {
            total_ns: i * 55_000,
            phases_ns,
            exec: ExecTiming {
                laser_ns: i * 5_000,
                ui_ns: i * 8_000,
                attach_ns: i * 1_000,
                haptic_ns: i * 2_000,
                input_ns: i * 3_000,
                other_ns: i * 1_000,
                ui_redraws: 1,
            },
            cmd_count: 4,
            submitted_windows: 1,
            polled_battery: false,
            polled_monitors: false,
        });
    }

    let report = perf.format_report().expect("non-empty report");
    assert!(report.contains("[perf] tick latency (n=10): P50=275.0us"));
    for label in [
        "events", "battery", "vr_input", "domain", "exec", "  laser", "  ui", "  attach",
        "  haptic", "  input", "  other", "submit", "monitors",
    ] {
        assert!(
            report.contains(label),
            "missing label {label:?} in:\n{report}"
        );
    }
    assert!(report.contains("max=550.0us"));
    assert!(report.contains("P99=  200.0us"));
    assert!(report.contains("P50=   40.0us"));
}

#[test]
fn format_spike_respects_threshold_boundary() {
    let below = TickPhaseNanos {
        total_ns: SPIKE_THRESHOLD_NS - 1,
        ..TickPhaseNanos::default()
    };
    assert_eq!(PerfBreakdown::format_spike(42, &below), None);

    let mut phases_ns = [0u64; PERF_PHASE_COUNT];
    phases_ns[PerfPhase::Events as usize] = 100_000;
    phases_ns[PerfPhase::Battery as usize] = 200_000;
    phases_ns[PerfPhase::VrInput as usize] = 300_000;
    phases_ns[PerfPhase::Domain as usize] = 50_000;
    phases_ns[PerfPhase::Exec as usize] = 900_000;
    phases_ns[PerfPhase::Submit as usize] = 400_000;
    phases_ns[PerfPhase::Monitors as usize] = 50_000;
    let at_threshold = TickPhaseNanos {
        total_ns: SPIKE_THRESHOLD_NS,
        phases_ns,
        exec: ExecTiming {
            laser_ns: 100_000,
            ui_ns: 600_000,
            attach_ns: 150_000,
            haptic_ns: 20_000,
            input_ns: 10_000,
            other_ns: 20_000,
            ui_redraws: 3,
        },
        cmd_count: 12,
        submitted_windows: 2,
        polled_battery: true,
        polled_monitors: false,
    };
    let line = PerfBreakdown::format_spike(42, &at_threshold).expect("spike at threshold");
    assert!(line.starts_with("[perf][spike] frame=42 total=2.00ms |"));
    assert!(line.contains("events=0.10"));
    assert!(line.contains("battery=0.20"));
    assert!(line.contains("vr_input=0.30"));
    assert!(line.contains("domain=0.05"));
    assert!(line.contains(
        "exec=0.90(laser=0.10 ui=0.60 attach=0.15 haptic=0.02 input=0.01 other=0.02 cmds=12 ui_n=3)"
    ));
    assert!(line.contains("submit=0.40(wins=2)"));
    assert!(line.contains("monitors=0.05(mon=0 bat=1)"));
}

#[test]
fn classify_exec_cmd_maps_all_buckets() {
    assert_eq!(
        classify_exec_cmd(&AppCommand::UpdateLaser {
            hand: Hand::Right,
            visual: LaserVisual::default(),
        }),
        ExecCmdBucket::Laser
    );

    let ui_cmds = [
        AppCommand::RedrawKeyboardKey {
            key_idx: 0,
            state: KeyVisualState::Normal,
        },
        AppCommand::SetKeyboardLayout {
            kind: KeyboardLayoutKind::Us,
            size: KeyboardSize::Compact,
        },
        AppCommand::RedrawWristUi,
        AppCommand::RedrawWristMedia,
        AppCommand::RedrawWristBattery,
        AppCommand::RedrawWristToast,
        AppCommand::RedrawDesktopBar(0),
    ];
    for cmd in ui_cmds {
        assert_eq!(classify_exec_cmd(&cmd), ExecCmdBucket::Ui, "{cmd:?}");
    }

    assert_eq!(
        classify_exec_cmd(&AppCommand::AttachWindowMonitor {
            window_id: 0,
            monitor_idx: 0,
            fps: 30,
        }),
        ExecCmdBucket::Attach
    );
    assert_eq!(
        classify_exec_cmd(&AppCommand::DetachWindow { window_id: 0 }),
        ExecCmdBucket::Attach
    );

    let input_cmds = [
        AppCommand::MoveMouseAbs { x: 1, y: 2 },
        AppCommand::MouseButton {
            button: MouseBtn::Left,
            pressed: true,
        },
        AppCommand::MouseWheel { delta: 120 },
        AppCommand::KeyScanCode {
            scancode: 0x1e,
            extended: false,
            pressed: true,
        },
        AppCommand::ReleaseAllInputs,
    ];
    for cmd in input_cmds {
        assert_eq!(classify_exec_cmd(&cmd), ExecCmdBucket::Input, "{cmd:?}");
    }

    assert_eq!(
        classify_exec_cmd(&AppCommand::TriggerHaptic {
            hand: Hand::Right,
            kind: HapticKind::HoverTick,
        }),
        ExecCmdBucket::Haptic
    );

    let other_cmds = [
        AppCommand::SetOverlayTransform {
            target: OverlayId::Wrist,
            transform: Affine3A::IDENTITY,
        },
        AppCommand::SetOverlayTransformTrackedDevice {
            target: OverlayId::Wrist,
            role: DeviceRole::LeftController,
            transform: Affine3A::IDENTITY,
        },
        AppCommand::SetOverlayVisible {
            target: OverlayId::Wrist,
            visible: true,
        },
        AppCommand::SetOverlayWidth {
            target: OverlayId::Wrist,
            width_meters: 0.2,
        },
        AppCommand::SetOverlayAlpha {
            target: OverlayId::Wrist,
            alpha: 1.0,
        },
        AppCommand::SetHighPriorityActionSet { active: true },
        AppCommand::SetWindowFps {
            window_id: 0,
            fps: 60,
        },
        AppCommand::MediaControl(MediaControlCmd::PlayPause),
        AppCommand::SaveConfigAsync,
        AppCommand::CycleTheme,
    ];
    for cmd in other_cmds {
        assert_eq!(classify_exec_cmd(&cmd), ExecCmdBucket::Other, "{cmd:?}");
    }
}
