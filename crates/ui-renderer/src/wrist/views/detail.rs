use domain::{MAX_TRACKED_DEVICES, ThemePalette, battery_detail_row_rect};

use crate::{FontCache, FontRole, GlassSurface, IconId, RectF};

use super::super::WristRenderSnapshot;
use super::super::text::{self, StackStr};

pub(in super::super) fn draw_battery_detail(
    surface: &mut GlassSurface,
    snap: &WristRenderSnapshot,
    palette: &ThemePalette,
    fonts: &mut FontCache,
) {
    surface.draw_icon(
        IconId::ArrowLeft,
        28.0,
        100.0,
        28.0,
        2.2,
        palette.text_primary,
    );
    let s = crate::i18n::strings(snap.language);
    surface.draw_text(
        fonts,
        FontRole::UiMedium,
        22.0,
        &s.back,
        64.0,
        122.0,
        palette.text_primary,
        None,
    );
    surface.draw_text(
        fonts,
        FontRole::UiMedium,
        26.0,
        &s.battery_title,
        190.0,
        122.0,
        palette.text_primary,
        None,
    );
    for slot in 0..MAX_TRACKED_DEVICES {
        draw_battery_row(surface, snap, palette, fonts, slot);
    }
}

pub(in super::super) fn draw_battery_row(
    surface: &mut GlassSurface,
    snap: &WristRenderSnapshot,
    palette: &ThemePalette,
    fonts: &mut FontCache,
    slot: usize,
) {
    let bat = snap.batteries[slot];
    if !bat.present {
        return;
    }
    let Some((x, y, _, _)) = battery_detail_row_rect(slot) else {
        return;
    };
    let (fx, fy) = (x as f32, y as f32);
    let color = text::battery_color(bat, palette);
    surface.draw_circle(fx + 20.0, fy + 26.0, 7.0, color);
    let mut label_buf = StackStr::<16>::new();
    let label = text::device_label(slot, snap.language, &mut label_buf);
    surface.draw_text(
        fonts,
        FontRole::UiMedium,
        20.0,
        label,
        fx + 38.0,
        fy + 33.0,
        palette.text_primary,
        None,
    );
    let (gx, gy, gw, gh) = (fx + 154.0, fy + 19.0, 190.0, 14.0);
    surface.draw_pill(RectF::new(gx, gy, gw, gh), palette.surface_muted, None);
    let ratio = if bat.level.is_finite() {
        bat.level.clamp(0.0, 1.0)
    } else {
        0.0
    };
    if ratio > 0.0 {
        surface.draw_pill(RectF::new(gx, gy, gw * ratio, gh), color, None);
    }
    if bat.is_charging {
        surface.draw_icon(
            IconId::Bolt,
            fx + 352.0,
            fy + 11.0,
            26.0,
            2.2,
            palette.charging,
        );
    }
    let pct = domain::normalize_battery(bat).1;
    let mut pct_buf = StackStr::<8>::new();
    let pct_text = text::format_percent(pct, &mut pct_buf);
    surface.draw_text(
        fonts,
        FontRole::UiRegular,
        22.0,
        pct_text,
        fx + 396.0,
        fy + 33.0,
        palette.text_primary,
        None,
    );
}
