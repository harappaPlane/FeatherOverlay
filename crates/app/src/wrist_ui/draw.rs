use domain::{DeviceBattery, LAUNCHER_BUTTONS, QUICK_SETTINGS_BUTTONS, WristButtonDef};
use tiny_skia::{Color, Paint, PathBuilder, Pixmap, Rect, Stroke, Transform};

use super::glyphs::{draw_centered_text, draw_text};
use super::style::{battery_color, button_palette, dynamic_button_label};
use super::{WRIST_TEX_HEIGHT, WRIST_TEX_WIDTH, WristUiSnapshot};

const BATTERY_LABELS: [&str; 8] = ["HMD", "L", "R", "T1", "T2", "T3", "T4", "T5"];

/// Renders the entire wrist watch UI into `pixmap` according to `snapshot`.
pub fn draw_wrist_scene(pixmap: &mut Pixmap, snapshot: &WristUiSnapshot) {
    pixmap.fill(Color::from_rgba8(18, 22, 30, 238));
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
            draw_button(pixmap, def, &dynamic_button_label(def, snapshot), snapshot);
        }
    } else {
        draw_clock_and_batteries(pixmap, snapshot);
        for def in LAUNCHER_BUTTONS {
            draw_button(pixmap, def, &dynamic_button_label(def, snapshot), snapshot);
        }
    }
}

fn draw_clock_and_batteries(pixmap: &mut Pixmap, snapshot: &WristUiSnapshot) {
    let (hh, mm, ss) = snapshot.clock_hms;
    let clock_str = format!("{hh:02}:{mm:02}:{ss:02}");
    draw_centered_text(
        pixmap,
        &clock_str,
        (16.0, 10.0, WRIST_TEX_WIDTH as f32 - 32.0, 38.0),
        4.5,
        Color::from_rgba8(238, 244, 255, 255),
    );

    let slot_w = 112.0_f32;
    let slot_h = 38.0_f32;
    let mut drawn = 0usize;
    for (idx, bat) in snapshot.batteries.iter().enumerate() {
        if !bat.present || drawn >= 8 {
            continue;
        }
        let col = drawn % 4;
        let row = drawn / 4;
        let x = 20.0 + col as f32 * 120.0;
        let y = 58.0 + row as f32 * 44.0;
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
    let title = if bat.is_charging {
        format!("{label} +{pct}%")
    } else {
        format!("{label} {pct}%")
    };
    draw_text(
        pixmap,
        &title,
        x + 8.0,
        y + 5.0,
        1.5,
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
    let info = format!("{diag:.2}M  {alpha}%");
    draw_centered_text(
        pixmap,
        &info,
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
    );
    fill_rect(pixmap, rx, ry, rw, rh, fill);
    stroke_rect(pixmap, rx, ry, rw, rh, border);

    let scale = if rh >= 52.0 { 2.4 } else { 2.0 };
    draw_centered_text(pixmap, label, (rx, ry, rw, rh), scale, text_color);
}

fn fill_rect(pixmap: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, color: Color) {
    if let Some(rect) = Rect::from_xywh(x, y, w, h) {
        let mut paint = Paint::default();
        paint.set_color(color);
        pixmap.fill_rect(rect, &paint, Transform::identity(), None);
    }
}

fn stroke_rect(pixmap: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, color: Color) {
    if let Some(rect) = Rect::from_xywh(x, y, w, h) {
        let mut pb = PathBuilder::new();
        pb.push_rect(rect);
        if let Some(path) = pb.finish() {
            let mut paint = Paint::default();
            paint.set_color(color);
            let stroke = Stroke {
                width: 2.0,
                ..Stroke::default()
            };
            pixmap.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
        }
    }
}
