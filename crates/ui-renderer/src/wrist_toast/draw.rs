use domain::{ThemePalette, WRIST_TOAST_VISIBLE_SLOTS, WristToastHit};

use crate::wrist::text::with_alpha;
use crate::{FontCache, FontRole, GlassSurface, RectF};

use super::super::WristToastRenderSnapshot;
use super::card;

const CLEAR_X: f32 = 274.0;
const CLEAR_Y: f32 = 0.0;
const CLEAR_WIDTH: f32 = 144.0;
const CLEAR_HEIGHT: f32 = 44.0;
const CLEAR_RADIUS: f32 = 22.0;
const SCROLL_X: f32 = 416.0;
const SCROLL_Y: f32 = 56.0;
const SCROLL_WIDTH: f32 = 6.0;
const SCROLL_HEIGHT: f32 = 412.0;

pub(super) const CARD_Y: [f32; WRIST_TOAST_VISIBLE_SLOTS] = [56.0, 198.0, 340.0];

pub(super) fn draw_all(
    surface: &mut GlassSurface,
    snap: &WristToastRenderSnapshot<'_>,
    palette: &ThemePalette,
    fonts: &mut FontCache,
) {
    draw_clear_pill(surface, snap, palette, fonts);
    for (slot, entry) in snap.entries.iter().enumerate() {
        if let Some(entry) = *entry {
            card::draw_card(surface, snap, palette, fonts, slot, entry);
        }
    }
    if snap.total_count > WRIST_TOAST_VISIBLE_SLOTS {
        draw_scrollbar(surface, snap, palette);
    }
}

fn draw_clear_pill(
    surface: &mut GlassSurface,
    snap: &WristToastRenderSnapshot<'_>,
    palette: &ThemePalette,
    fonts: &mut FontCache,
) {
    let hovered = snap.hovered == Some(WristToastHit::ClearAll);
    let pressed = snap.pressed == Some(WristToastHit::ClearAll);
    let rect = RectF::new(CLEAR_X, CLEAR_Y, CLEAR_WIDTH, CLEAR_HEIGHT);
    surface.draw_work_glass_panel(rect, CLEAR_RADIUS, palette);
    if hovered || pressed {
        let fill = if pressed {
            palette.surface_pressed
        } else {
            palette.surface_hover
        };
        surface.draw_rounded_rect(
            RectF::new(
                CLEAR_X + 2.0,
                CLEAR_Y + 2.0,
                CLEAR_WIDTH - 4.0,
                CLEAR_HEIGHT - 4.0,
            ),
            CLEAR_RADIUS - 2.0,
            fill,
            None,
        );
    }
    let label = &crate::i18n::strings(snap.language).clear_all;
    let width = fonts.measure_text(FontRole::UiMedium, 18.0, label);
    let x = CLEAR_X + (CLEAR_WIDTH - width) * 0.5;
    surface.draw_text(
        fonts,
        FontRole::UiMedium,
        18.0,
        label,
        x,
        29.0,
        palette.text_primary,
        None,
    );
}

fn draw_scrollbar(
    surface: &mut GlassSurface,
    snap: &WristToastRenderSnapshot<'_>,
    palette: &ThemePalette,
) {
    surface.draw_pill(
        RectF::new(SCROLL_X, SCROLL_Y, SCROLL_WIDTH, SCROLL_HEIGHT),
        with_alpha(palette.surface_muted, 0.8),
    );
    let visible = WRIST_TOAST_VISIBLE_SLOTS as f32;
    let total = snap.total_count as f32;
    let thumb_h = (SCROLL_HEIGHT * visible / total).clamp(24.0, SCROLL_HEIGHT);
    let max_scroll = snap.total_count.saturating_sub(WRIST_TOAST_VISIBLE_SLOTS);
    let ratio = if max_scroll == 0 {
        0.0
    } else {
        (snap.scroll_row.min(max_scroll) as f32 / max_scroll as f32).clamp(0.0, 1.0)
    };
    let y = SCROLL_Y + (SCROLL_HEIGHT - thumb_h) * ratio;
    surface.draw_pill(
        RectF::new(SCROLL_X, y, SCROLL_WIDTH, thumb_h),
        palette.accent,
    );
}
