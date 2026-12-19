use core::fmt::Write as _;

use domain::{DeviceBattery, Hand, KeyboardLayoutKind, WristButtonAction, WristButtonDef};
use tiny_skia::Color;

use super::WristUiSnapshot;
use super::stack_str::StackStr;

/// Stack-allocated buffer type holding a wrist button label.
pub(super) type WristLabel = StackStr<32>;

/// Returns `(fill, border, text)` colors for a wrist button interaction state.
pub(super) fn button_palette(pressed: bool, hovered: bool, active: bool) -> (Color, Color, Color) {
    let rgba = |r, g, b| Color::from_rgba8(r, g, b, 255);
    if pressed {
        (rgba(46, 124, 246), rgba(180, 218, 255), rgba(255, 255, 255))
    } else if hovered {
        (rgba(62, 78, 108), rgba(130, 170, 235), rgba(245, 248, 255))
    } else if active {
        (rgba(32, 64, 58), rgba(64, 184, 136), rgba(230, 250, 240))
    } else {
        (rgba(38, 44, 58), rgba(78, 88, 110), rgba(220, 228, 242))
    }
}

/// Returns whether a wrist button represents an active/ON toggle state.
pub(super) fn is_button_active(action: WristButtonAction, snapshot: &WristUiSnapshot) -> bool {
    match action {
        WristButtonAction::ToggleDesktop => snapshot.desktop_visible,
        WristButtonAction::ToggleKeyboard => snapshot.keyboard_visible,
        _ => false,
    }
}

/// Builds the (possibly state-dependent) label shown on a wrist button without heap allocation.
pub(super) fn dynamic_button_label(def: &WristButtonDef, snapshot: &WristUiSnapshot) -> WristLabel {
    let mut label = WristLabel::new();
    match def.action {
        WristButtonAction::CycleCaptureFps => {
            let _ = write!(
                &mut label,
                "CAPTURE FPS: {}",
                snapshot.config.performance.capture_fps
            );
        }
        WristButtonAction::ToggleWristHand => {
            label.push_str(match snapshot.config.wrist.hand {
                Hand::Left => "WRIST: LEFT",
                Hand::Right => "WRIST: RIGHT",
            });
        }
        WristButtonAction::ToggleKeyboardLayout => {
            label.push_str(match snapshot.config.keyboard.layout {
                KeyboardLayoutKind::Jis => "LAYOUT: JIS",
                KeyboardLayoutKind::Us => "LAYOUT: US",
            });
        }
        WristButtonAction::SwitchMonitor => {
            let _ = write!(&mut label, "MON {}", snapshot.current_monitor_idx + 1);
        }
        WristButtonAction::ToggleDesktop => {
            label.push_str(if snapshot.desktop_visible {
                "DESKTOP: ON"
            } else {
                "DESKTOP: OFF"
            });
        }
        WristButtonAction::ToggleKeyboard => {
            label.push_str(if snapshot.keyboard_visible {
                "KB: ON"
            } else {
                "KB: OFF"
            });
        }
        _ => label.push_ascii_uppercase(def.label),
    }
    label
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
