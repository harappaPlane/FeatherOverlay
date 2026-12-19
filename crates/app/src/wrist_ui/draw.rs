use core::fmt::Write as _;

use domain::{DeviceBattery, LAUNCHER_BUTTONS, QUICK_SETTINGS_BUTTONS, WristButtonDef};
use tiny_skia::{BlendMode, Color, Paint, Pixmap, Rect, Transform};

use super::glyphs::{draw_centered_text, draw_text};
use super::stack_str::StackStr;
use super::style::{battery_color, button_palette, dynamic_button_label, is_button_active};
use super::{WRIST_TEX_HEIGHT, WRIST_TEX_WIDTH, WristUiSnapshot};

const BATTERY_LABELS: [&str; 8] = ["HMD", "L", "R", "T1", "T2", "T3", "T4", "T5"];

/// Pixel rectangle `(x, y, width, height)` covering the clock header area.
pub const WRIST_CLOCK_RECT: (u32, u32, u32, u32) = (16, 10, 480, 38);

/// Renders the entire wrist watch UI into `pixmap` according to `snapshot`.
pub fn draw_wrist_scene(pixmap: &mut Pixmap, snapshot: &WristUiSnapshot) {
    pixmap.fill(wrist_background());
    stroke_rect(
        pixmap,
        3.0,
        3.0,
        WRIST_TEX_WIDTH as f32 - 6.0,
        WRIST_TEX_HEIGHT as f32 - 6.0,
        Color::from_rgba8(72, 92, 128, 255),
    );

    if snapshot.quick_settings_open {
        draw_quick_settings_header(pixmap, snapshot);
        for def in QUICK_SETTINGS_BUTTONS {
            let label = dynamic_button_label(def, snapshot);
            draw_button(pixmap, def, label.as_str(), snapshot);
        }
    } else {
        draw_clock_and_batteries(pixmap, snapshot);
        for def in LAUNCHER_BUTTONS {
            let label = dynamic_button_label(def, snapshot);
            draw_button(pixmap, def, label.as_str(), snapshot);
        }
    }
}

/// Repaints only the clock header rectangle for partial redraws.
pub(super) fn draw_clock_only(pixmap: &mut Pixmap, clock_hms: (u8, u8, u8)) {
    let (x, y, w, h) = WRIST_CLOCK_RECT;
    fill_rect_blend(
        pixmap,
        x as f32,
        y as f32,
        w as f32,
        h as f32,
        wrist_background(),
        BlendMode::Source,
    );
    draw_clock_text(pixmap, clock_hms);
}

fn wrist_background() -> Color {
    Color::from_rgba8(18, 22, 30, 238)
}

fn draw_clock_text(pixmap: &mut Pixmap, clock_hms: (u8, u8, u8)) {
    let (hh, mm, ss) = clock_hms;
    let mut clock = StackStr::<16>::new();
    let _ = write!(&mut clock, "{hh:02}:{mm:02}:{ss:02}");
    let (x, y, w, h) = WRIST_CLOCK_RECT;
    draw_centered_text(
        pixmap,
        clock.as_str(),
        (x as f32, y as f32, w as f32, h as f32),
        4.5,
        Color::from_rgba8(238, 244, 255, 255),
    );
}

fn draw_clock_and_batteries(pixmap: &mut Pixmap, snapshot: &WristUiSnapshot) {
    draw_clock_text(pixmap, snapshot.clock_hms);

    let (slot_w, slot_h) = (112.0_f32, 38.0_f32);
    let mut drawn = 0usize;
    for (idx, bat) in snapshot.batteries.iter().enumerate() {
        if !bat.present || drawn >= 8 {
            continue;
        }
        let (col, row) = (drawn % 4, drawn / 4);
        let (x, y) = (20.0 + col as f32 * 120.0, 58.0 + row as f32 * 44.0);
        draw_battery_pill(pixmap, BATTERY_LABELS[idx], *bat, x, y, slot_w, slot_h);
        drawn += 1;
    }

    if drawn == 0 {
        draw_centered_text(
            pixmap,
            "NO BATTERY INFO",
            (20.0, 58.0, WRIST_TEX_WIDTH as f32 - 40.0, 40.0),
            2.0,
            Color::from_rgba8(140, 152, 174, 255),
        );
    }
}

fn draw_battery_pill(
    pixmap: &mut Pixmap,
    label: &str,
    bat: DeviceBattery,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
) {
    fill_rect(pixmap, x, y, w, h, Color::from_rgba8(32, 38, 52, 255));
    let pct = (bat.level.clamp(0.0, 1.0) * 100.0).round() as u32;
    let mut title = StackStr::<24>::new();
    if bat.is_charging {
        let _ = write!(&mut title, "{label} +{pct}%");
    } else {
        let _ = write!(&mut title, "{label} {pct}%");
    }
    draw_text(
        pixmap,
        title.as_str(),
        x + 4.0,
        y + 5.0,
        2.0,
        Color::from_rgba8(225, 232, 245, 255),
    );

    let (bar_x, bar_y, bar_w) = (x + 8.0, y + h - 11.0, w - 16.0);
    fill_rect(
        pixmap,
        bar_x,
        bar_y,
        bar_w,
        6.0,
        Color::from_rgba8(55, 62, 78, 255),
    );
    let fill_w = (bar_w * bat.level.clamp(0.0, 1.0)).max(2.0);
    fill_rect(pixmap, bar_x, bar_y, fill_w, 6.0, battery_color(bat));
}

fn draw_quick_settings_header(pixmap: &mut Pixmap, snapshot: &WristUiSnapshot) {
    let diag = snapshot.config.display.diagonal_meters;
    let alpha = (snapshot.config.display.opacity * 100.0).round() as u32;
    let mut info = StackStr::<24>::new();
    let _ = write!(&mut info, "{diag:.2}M  {alpha}%");
    draw_centered_text(
        pixmap,
        info.as_str(),
        (170.0, 16.0, 320.0, 52.0),
        2.5,
        Color::from_rgba8(220, 232, 255, 255),
    );
}

fn draw_button(pixmap: &mut Pixmap, def: &WristButtonDef, label: &str, snapshot: &WristUiSnapshot) {
    let (w, h) = (WRIST_TEX_WIDTH as f32, WRIST_TEX_HEIGHT as f32);
    let (rx, ry) = (def.u_min * w, def.v_min * h);
    let rw = ((def.u_max - def.u_min) * w).max(4.0);
    let rh = ((def.v_max - def.v_min) * h).max(4.0);

    let (fill, border, text_color) = button_palette(
        snapshot.pressed_btn == Some(def.action),
        snapshot.hovered_btn == Some(def.action),
        is_button_active(def.action, snapshot),
    );
    fill_rect(pixmap, rx, ry, rw, rh, fill);
    stroke_rect(pixmap, rx, ry, rw, rh, border);

    let scale = if rh >= 52.0 { 2.4 } else { 2.0 };
    draw_centered_text(pixmap, label, (rx, ry, rw, rh), scale, text_color);
}

fn fill_rect(pixmap: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, color: Color) {
    fill_rect_blend(pixmap, x, y, w, h, color, BlendMode::SourceOver);
}

fn fill_rect_blend(
    pixmap: &mut Pixmap,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    color: Color,
    blend: BlendMode,
) {
    if let Some(rect) = Rect::from_xywh(x, y, w, h) {
        let mut paint = Paint::default();
        paint.set_color(color);
        paint.blend_mode = blend;
        pixmap.fill_rect(rect, &paint, Transform::identity(), None);
    }
}

fn stroke_rect(pixmap: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, color: Color) {
    let thickness = 2.0;
    fill_rect(pixmap, x, y, w, thickness, color);
    fill_rect(pixmap, x, y + h - thickness, w, thickness, color);
    fill_rect(pixmap, x, y, thickness, h, color);
    fill_rect(pixmap, x + w - thickness, y, thickness, h, color);
}
