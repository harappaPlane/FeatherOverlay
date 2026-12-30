use domain::{DOCK_BUTTONS, ThemePalette, WRIST_HOME_BATTERY_HIT_RECT, WristButtonAction};

use crate::{FontCache, FontRole, GlassSurface, IconId, RectF};

use super::WristRenderSnapshot;
use super::text::{self, StackStr};

mod dock;

pub(super) use dock::{dock_visual_changed, draw_dock_button};

pub(super) fn draw_home(
    surface: &mut GlassSurface,
    snap: &WristRenderSnapshot,
    palette: &ThemePalette,
    fonts: &mut FontCache,
) {
    draw_clock(surface, snap, palette, fonts);
    draw_hmd_battery(surface, snap, palette, fonts);
    for def in DOCK_BUTTONS {
        draw_dock_button(surface, snap, palette, def);
    }
}

pub(super) fn draw_clock(
    surface: &mut GlassSurface,
    snap: &WristRenderSnapshot,
    palette: &ThemePalette,
    fonts: &mut FontCache,
) {
    let mut date = StackStr::<24>::new();
    let date_text = text::format_date(snap.clock, snap.language, &mut date);
    let date_color = text::with_alpha(palette.text_primary, 0.6);
    surface.draw_text(
        fonts,
        FontRole::UiRegular,
        22.0,
        date_text,
        28.0,
        42.0,
        date_color,
        None,
    );

    let (hh, mm) = text::format_hhmm(snap.clock);
    let digits_px = 92.0;
    let colon_px = 73.6;
    let colon_margin = 3.0;
    let w_hh = fonts.measure_text(FontRole::ClockLight, digits_px, hh.as_str());
    let w_colon = fonts.measure_text(FontRole::ClockLight, colon_px, ":");
    let w_mm = fonts.measure_text(FontRole::ClockLight, digits_px, mm.as_str());
    let total = w_hh + colon_margin + w_colon + colon_margin + w_mm;
    let x0 = 256.0 - total * 0.5;
    let baseline = 178.0;
    let primary = palette.text_primary;
    let shadow = Some(palette.text_shadow);
    surface.draw_text(
        fonts,
        FontRole::ClockLight,
        digits_px,
        hh.as_str(),
        x0,
        baseline,
        primary,
        shadow,
    );
    surface.draw_text(
        fonts,
        FontRole::ClockLight,
        colon_px,
        ":",
        x0 + w_hh + colon_margin,
        baseline - 7.0,
        text::with_alpha(primary, 0.6),
        shadow,
    );
    surface.draw_text(
        fonts,
        FontRole::ClockLight,
        digits_px,
        mm.as_str(),
        x0 + w_hh + colon_margin * 2.0 + w_colon,
        baseline,
        primary,
        shadow,
    );
}

pub(super) fn draw_hmd_battery(
    surface: &mut GlassSurface,
    snap: &WristRenderSnapshot,
    palette: &ThemePalette,
    fonts: &mut FontCache,
) {
    let (x, y, w, h) = WRIST_HOME_BATTERY_HIT_RECT;
    let (fx, fy, fw, fh) = (x as f32, y as f32, w as f32, h as f32);
    let action = WristButtonAction::ToggleBatteryDetail;
    let hovered = snap.hovered == Some(action);
    let pressed = snap.pressed == Some(action);
    if hovered || pressed || snap.battery_detail_open {
        let fill = if pressed {
            palette.surface_pressed
        } else if hovered {
            palette.surface_hover
        } else {
            text::with_alpha(palette.accent, 0.20)
        };
        surface.draw_pill(RectF::new(fx, fy, fw, fh), fill);
    }
    let bat = snap.batteries[0];
    if !bat.present {
        if snap.batteries[1..].iter().any(|b| b.present) {
            let label = "--%";
            let text_w = fonts.measure_text(FontRole::UiRegular, 18.0, label);
            surface.draw_circle(fx + 14.0, fy + fh * 0.5, 5.0, palette.text_secondary);
            surface.draw_text(
                fonts,
                FontRole::UiRegular,
                18.0,
                label,
                fx + fw - 12.0 - text_w,
                fy + 34.5,
                palette.text_secondary,
                None,
            );
        }
        return;
    }
    let color = text::battery_color(bat, palette);
    let pct = domain::normalize_battery(bat).1;
    let mut buf = StackStr::<8>::new();
    let pct_text = text::format_percent(pct, &mut buf);
    let text_w = fonts.measure_text(FontRole::UiRegular, 18.0, pct_text);
    let cy = fy + fh * 0.5;
    surface.draw_circle(fx + 14.0, cy, 5.0, color);
    if bat.is_charging {
        surface.draw_icon(
            IconId::Bolt,
            fx + 21.0,
            cy - 7.5,
            15.0,
            1.8,
            palette.charging,
        );
    }
    surface.draw_text(
        fonts,
        FontRole::UiRegular,
        18.0,
        pct_text,
        fx + fw - 12.0 - text_w,
        fy + 34.5,
        palette.text_primary,
        None,
    );
}
