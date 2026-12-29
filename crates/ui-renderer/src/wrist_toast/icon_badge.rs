use domain::{ThemePalette, ToastKind, WristToastEntry};

use crate::{GlassSurface, IconId, RectF};

use super::ToastCardContent;

const ICON_X: f32 = 16.0;
const ICON_Y_OFFSET: f32 = 40.0;
const ICON_SIZE: f32 = 48.0;
const ICON_RADIUS: f32 = 12.0;
const ICON_GLYPH_SIZE: f32 = 26.0;
const ICON_GLYPH_STROKE: f32 = 2.0;
const ICON_RGBA_LEN: usize = 48 * 48 * 4;

pub(super) fn draw_badge(
    surface: &mut GlassSurface,
    faded: &ThemePalette,
    card: Option<ToastCardContent<'_>>,
    entry: WristToastEntry,
    card_y: f32,
) {
    let rect = RectF::new(ICON_X, card_y + ICON_Y_OFFSET, ICON_SIZE, ICON_SIZE);
    match entry.toast.kind {
        ToastKind::Windows { .. } => {
            let icon = card
                .and_then(|content| content.icon_rgba_pm)
                .filter(|bytes| bytes.len() == ICON_RGBA_LEN);
            if let Some(bytes) = icon {
                surface.draw_image_rgba_pm(rect, ICON_RADIUS, bytes);
            } else {
                draw_badge_glyph(surface, rect, faded.accent, IconId::Bell, faded.accent_text);
            }
        }
        ToastKind::LowBattery { .. } => {
            draw_badge_glyph(
                surface,
                rect,
                faded.danger,
                IconId::BatteryLow,
                faded.accent_text,
            );
        }
        ToastKind::Notice(_) => {
            draw_badge_glyph(surface, rect, faded.accent, IconId::Bell, faded.accent_text);
        }
    }
}

fn draw_badge_glyph(
    surface: &mut GlassSurface,
    rect: RectF,
    fill: domain::Rgba8,
    icon: IconId,
    color: domain::Rgba8,
) {
    surface.draw_rounded_rect(rect, ICON_RADIUS, fill, None);
    let offset = (ICON_SIZE - ICON_GLYPH_SIZE) * 0.5;
    surface.draw_icon(
        icon,
        rect.x + offset,
        rect.y + offset,
        ICON_GLYPH_SIZE,
        ICON_GLYPH_STROKE,
        color,
    );
}
