use domain::{ThemePalette, WristToastEntry};

use crate::{FontCache, GlassSurface, RectF};

use super::super::WristToastRenderSnapshot;
use super::draw::CARD_Y;
use super::{card_text, icon_badge, style};

const CARD_X: f32 = 0.0;
const CARD_WIDTH: f32 = 408.0;
const CARD_HEIGHT: f32 = 128.0;
const CARD_RADIUS: f32 = 22.0;
const SLOT_OPACITY: [f32; 3] = [1.0, 0.85, 0.65];

pub(super) fn draw_card(
    surface: &mut GlassSurface,
    snap: &WristToastRenderSnapshot<'_>,
    palette: &ThemePalette,
    fonts: &mut FontCache,
    slot: usize,
    entry: WristToastEntry,
) {
    let active = style::slot_active(snap, slot);
    let opacity = if active { 1.0 } else { SLOT_OPACITY[slot] };
    let faded = style::scale_palette(palette, opacity);
    let y = CARD_Y[slot];
    surface.draw_work_glass_panel(
        RectF::new(CARD_X, y, CARD_WIDTH, CARD_HEIGHT),
        CARD_RADIUS,
        &faded,
    );
    let card = snap.windows_cards[slot];
    icon_badge::draw_badge(surface, &faded, card, entry, y);
    card_text::draw_text_column(surface, snap, &faded, fonts, slot, entry, y, active);
}
