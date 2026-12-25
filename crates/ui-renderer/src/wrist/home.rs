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
        32.0,
        112.0,
        date_color,
        None,
    );

    let (hh, mm) = text::format_hhmm(snap.clock);
    let digits_px = 92.0;
    let colon_px = 73.6;
    let w_hh = fonts.measure_text(FontRole::ClockLight, digits_px, hh.as_str());
    let w_colon = fonts.measure_text(FontRole::ClockLight, colon_px, ":");
    let w_mm = fonts.measure_text(FontRole::ClockLight, digits_px, mm.as_str());
    let x0 = 256.0 - (w_hh + w_colon + w_mm) * 0.5;
    let baseline = 254.0;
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
        x0 + w_hh,
        baseline,
        text::with_alpha(primary, 0.6),
        shadow,
    );
    surface.draw_text(
        fonts,
        FontRole::ClockLight,
        digits_px,
        mm.as_str(),
        x0 + w_hh + w_colon,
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
    if hovered || pressed {
        let fill = if pressed {
            palette.surface_pressed
        } else {
            palette.surface_hover
        };
        surface.draw_pill(RectF::new(fx, fy, fw, fh), fill, None);
    }
    let bat = snap.batteries[0];
    if !bat.present {
        if snap.batteries[1..].iter().any(|b| b.present) {
            surface.draw_circle(fx + 16.0, fy + 30.0, 6.0, palette.text_secondary);
            surface.draw_text(
                fonts,
                FontRole::UiRegular,
                18.0,
                "--%",
                fx + 30.0,
                fy + 37.0,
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
    if bat.is_charging {
        surface.draw_circle(fx + 12.0, fy + 30.0, 5.0, color);
        surface.draw_icon(
            IconId::Bolt,
            fx + 19.0,
            fy + 23.0,
            14.0,
            1.8,
            palette.charging,
        );
        surface.draw_text(
            fonts,
            FontRole::UiRegular,
            15.0,
            pct_text,
            fx + 34.0,
            fy + 36.0,
            palette.text_primary,
            None,
        );
    } else {
        surface.draw_circle(fx + 16.0, fy + 30.0, 6.0, color);
        surface.draw_text(
            fonts,
            FontRole::UiRegular,
            18.0,
            pct_text,
            fx + 30.0,
            fy + 37.0,
            palette.text_primary,
            None,
        );
    }
}

pub(super) fn draw_toast(
    surface: &mut GlassSurface,
    snap: &WristRenderSnapshot,
    palette: &ThemePalette,
    fonts: &mut FontCache,
) {
    let Some(toast) = snap.active_toast else {
        return;
    };
    surface.draw_work_glass_panel(RectF::new(8.0, 2.0, 496.0, 60.0), 20.0, palette);
    surface.draw_circle(32.0, 32.0, 6.0, palette.danger);
    let mut buf = StackStr::<128>::new();
    let label = text::format_toast(toast, snap.language, &mut buf);
    surface.draw_text(
        fonts,
        FontRole::UiMedium,
        22.0,
        label,
        48.0,
        39.0,
        palette.text_primary,
        None,
    );
}
