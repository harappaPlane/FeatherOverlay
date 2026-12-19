#![allow(dead_code)]

use domain::{
    AppCommand, AppState, ControllerSample, InteractionMode, KeyboardLayoutKind::Us, MouseBtn,
};
use glam::{Affine3A, Vec2, Vec3};

use super::{aim_at_keyboard_key, ray_aimed_at_desktop};

pub fn d(state: &AppState, uv: Vec2, v: f32) -> ControllerSample {
    let mut c = ray_aimed_at_desktop(state, uv);
    c.trigger_value = v;
    c
}

pub fn key_aim(state: &AppState, label: &str, v: f32) -> ControllerSample {
    let mut c = aim_at_keyboard_key(state, Us, label);
    c.trigger_value = v;
    c
}

pub fn flag(mut c: ControllerSample, bits: u8) -> ControllerSample {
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

pub fn grab_sample(pressed: bool) -> ControllerSample {
    ControllerSample {
        valid: true,
        pose: Affine3A::from_translation(Vec3::new(0.4, 0.1, 0.2)),
        grab_pressed: pressed,
        stick: Vec2::new(0.0, 0.5),
        ..Default::default()
    }
}

pub fn btn(button: MouseBtn, pressed: bool) -> AppCommand {
    AppCommand::MouseButton { button, pressed }
}

pub fn key(scancode: u16, pressed: bool) -> AppCommand {
    AppCommand::KeyScanCode {
        scancode,
        extended: false,
        pressed,
    }
}

pub fn has_move(cmds: &[AppCommand]) -> bool {
    cmds.iter()
        .any(|c| matches!(c, AppCommand::MoveMouseAbs { .. }))
}

pub fn clicking(state: &AppState, dragging: bool) -> bool {
    matches!(
        state.mode,
        InteractionMode::ClickingOrDragging { is_dragging, .. } if is_dragging == dragging
    )
}
