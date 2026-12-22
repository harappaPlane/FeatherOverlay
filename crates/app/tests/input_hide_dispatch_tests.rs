//! Cross-crate PR-A (P0-01) regression test: `domain::AppState` emits
//! `MouseButton(false)` + `ReleaseAllInputs` on desktop hide, and dispatching
//! through `WinInputSender` must deliver `MOUSEEVENTF_LEFTUP` to the OS.

use domain::{
    AppCommand, AppConfig, AppState, ControllerSample, FrameInput, MonitorLayout, MonitorRect,
    new_command_buffer,
};
use glam::{Affine3A, Vec3};
use platform_win::WinInputSender;
use windows::Win32::UI::Input::KeyboardAndMouse::{INPUT, INPUT_MOUSE, MOUSEEVENTF_LEFTUP};

fn dispatch_commands(
    cmds: &[AppCommand],
    sender: &mut WinInputSender,
    sent_os_events: &mut Vec<INPUT>,
) {
    for cmd in cmds {
        match *cmd {
            AppCommand::MoveMouseAbs { x, y } => sender.queue_mouse_move(x, y).unwrap(),
            AppCommand::MouseButton { button, pressed } => {
                sender.queue_mouse_button(button, pressed).unwrap();
            }
            AppCommand::KeyScanCode {
                scancode,
                extended,
                pressed,
            } => sender
                .queue_key_scancode(scancode, extended, pressed)
                .unwrap(),
            AppCommand::ReleaseAllInputs => {
                sender
                    .release_all_stuck_inputs_with(|i| {
                        sent_os_events.extend_from_slice(i);
                        Ok(u32::try_from(i.len()).unwrap())
                    })
                    .unwrap();
            }
            _ => {}
        }
    }
    sender
        .flush_batch_with(|i| {
            sent_os_events.extend_from_slice(i);
            Ok(u32::try_from(i.len()).unwrap())
        })
        .unwrap();
}

#[test]
fn domain_click_then_desktop_hide_delivers_left_up_to_os() {
    let layout = MonitorLayout::from_monitors(&[MonitorRect {
        left: 0,
        top: 0,
        width: 1920,
        height: 1080,
        is_primary: true,
    }]);
    let mut cfg = AppConfig::default();
    cfg.wrist.enabled = false;
    let mut state = AppState::new(cfg, layout);
    let mut cmds = new_command_buffer();
    let mut sender = WinInputSender::new();

    // Initial window 0 placement.
    state
        .add_window(Affine3A::IDENTITY, &mut cmds)
        .expect("spawn window 0");
    state.tick(&FrameInput::default(), &cfg, &mut cmds);

    // Tick 1: aim at desktop center and press trigger -> LeftDown flushed to OS.
    let win0 = state.window(0).expect("window 0");
    let (w, h) = win0.size;
    let local = Vec3::new((0.5 - 0.5) * w, (0.5 - 0.5) * h, 1.0);
    let mut right = ControllerSample {
        valid: true,
        pose: Affine3A::from_translation(win0.pose.transform_point3(local)),
        trigger_value: 0.9,
        ..Default::default()
    };
    let mut sent_os_events: Vec<INPUT> = Vec::new();
    state.tick(
        &FrameInput {
            now_ms: 10,
            dt_secs: 1.0 / 90.0,
            right,
            ..Default::default()
        },
        &cfg,
        &mut cmds,
    );
    dispatch_commands(&cmds, &mut sender, &mut sent_os_events);
    assert!(sender.tracker().has_stuck_inputs());
    sent_os_events.clear();

    // Tick 2: hide desktop while trigger is still held.
    right.toggle_overlay = true;
    state.tick(
        &FrameInput {
            now_ms: 21,
            dt_secs: 1.0 / 90.0,
            right,
            ..Default::default()
        },
        &cfg,
        &mut cmds,
    );
    assert!(cmds.contains(&AppCommand::ReleaseAllInputs));
    dispatch_commands(&cmds, &mut sender, &mut sent_os_events);

    assert!(!sender.tracker().has_stuck_inputs());
    let has_left_up = sent_os_events.iter().any(|inp| unsafe {
        inp.r#type == INPUT_MOUSE && inp.Anonymous.mi.dwFlags == MOUSEEVENTF_LEFTUP
    });
    assert!(
        has_left_up,
        "OS must receive MOUSEEVENTF_LEFTUP when desktop hides mid-click"
    );
}
