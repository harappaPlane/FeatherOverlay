use domain::{DeviceBattery, Hand, KeyboardLayoutKind, WristButtonAction, WristButtonDef};
use tiny_skia::Color;

use super::WristUiSnapshot;

/// Returns `(fill, border, text)` colors for a wrist button interaction state.
pub(super) fn button_palette(pressed: bool, hovered: bool) -> (Color, Color, Color) {
    let rgba = |r, g, b| Color::from_rgba8(r, g, b, 255);
    if pressed {
        (rgba(46, 124, 246), rgba(180, 218, 255), rgba(255, 255, 255))
    } else if hovered {
        (rgba(62, 78, 108), rgba(130, 170, 235), rgba(245, 248, 255))
    } else {
        (rgba(38, 44, 58), rgba(78, 88, 110), rgba(220, 228, 242))
    }
}

/// Builds the (possibly state-dependent) label shown on a wrist button.
pub(super) fn dynamic_button_label(def: &WristButtonDef, snapshot: &WristUiSnapshot) -> String {
    match def.action {
        WristButtonAction::CycleCaptureFps => {
            format!("CAPTURE FPS: {}", snapshot.config.performance.capture_fps)
        }
        WristButtonAction::ToggleWristHand => match snapshot.config.wrist.hand {
            Hand::Left => "WRIST: LEFT".to_owned(),
            Hand::Right => "WRIST: RIGHT".to_owned(),
        },
        WristButtonAction::ToggleKeyboardLayout => match snapshot.config.keyboard.layout {
            KeyboardLayoutKind::Jis => "LAYOUT: JIS".to_owned(),
            KeyboardLayoutKind::Us => "LAYOUT: US".to_owned(),
        },
        WristButtonAction::SwitchMonitor => format!("MON {}", snapshot.current_monitor_idx + 1),
        _ => def.label.to_ascii_uppercase(),
    }
}

/// Battery bar color: blue while charging, then green / amber / red by level.
pub(super) fn battery_color(bat: DeviceBattery) -> Color {
    if bat.is_charging {
        Color::from_rgba8(64, 180, 255, 255)
    } else if bat.level >= 0.5 {
        Color::from_rgba8(56, 200, 118, 255)
    } else if bat.level >= 0.2 {
        Color::from_rgba8(235, 178, 45, 255)
    } else {
        Color::from_rgba8(232, 72, 72, 255)
    }
}
