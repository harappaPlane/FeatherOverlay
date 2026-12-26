use domain::{ThemePalette, ToastKind, WristToastEntry, WristToastHit};

use crate::text_fit::truncate_with_ellipsis;
use crate::wrist::text::{self, StackStr, with_alpha};
use crate::{FontCache, FontRole, GlassSurface, IconId, RectF};

use super::super::WristToastRenderSnapshot;
use super::draw::CARD_Y;

const CARD_X: f32 = 0.0;
const CARD_WIDTH: f32 = 408.0;
const CARD_HEIGHT: f32 = 128.0;
const CARD_RADIUS: f32 = 22.0;
const SLOT_OPACITY: [f32; 3] = [1.0, 0.85, 0.65];
const DISMISS_X: f32 = 364.0;
const DISMISS_SIZE: f32 = 44.0;

fn slot_active(snap: &WristToastRenderSnapshot, slot: usize) -> bool {
    let card = Some(WristToastHit::Card(slot));
    let dismiss = Some(WristToastHit::DismissSlot(slot));
    snap.hovered == card
        || snap.pressed == card
        || snap.hovered == dismiss
        || snap.pressed == dismiss
}

fn scale_palette(palette: &ThemePalette, opacity: f32) -> ThemePalette {
    if opacity >= 1.0 {
        return *palette;
    }
    let f = |color| with_alpha(color, opacity);
    ThemePalette {
        panel_bg: f(palette.panel_bg),
        surface: f(palette.surface),
        surface_muted: f(palette.surface_muted),
        surface_hover: f(palette.surface_hover),
        surface_pressed: f(palette.surface_pressed),
        border: f(palette.border),
        border_hover: f(palette.border_hover),
        text_primary: f(palette.text_primary),
        text_secondary: f(palette.text_secondary),
        accent: f(palette.accent),
        accent_text: f(palette.accent_text),
        warning: f(palette.warning),
        danger: f(palette.danger),
        laser: f(palette.laser),
        charging: f(palette.charging),
        glass_sheen_top: f(palette.glass_sheen_top),
        glass_sheen_bottom: f(palette.glass_sheen_bottom),
        glass_edge_top: f(palette.glass_edge_top),
        glass_edge_bottom: f(palette.glass_edge_bottom),
        text_shadow: f(palette.text_shadow),
    }
}

pub(super) fn draw_card(
    surface: &mut GlassSurface,
    snap: &WristToastRenderSnapshot,
    palette: &ThemePalette,
    fonts: &mut FontCache,
    slot: usize,
    entry: WristToastEntry,
) {
    let active = slot_active(snap, slot);
    let opacity = if active { 1.0 } else { SLOT_OPACITY[slot] };
    let faded = scale_palette(palette, opacity);
    let y = CARD_Y[slot];
    surface.draw_work_glass_panel(
        RectF::new(CARD_X, y, CARD_WIDTH, CARD_HEIGHT),
        CARD_RADIUS,
        &faded,
    );
    let dot = match entry.toast.kind {
        ToastKind::LowBattery { .. } => faded.danger,
        ToastKind::Notice(_) => faded.accent,
    };
    surface.draw_circle(30.0, y + 64.0, 7.0, dot);
    let mut label_buf = StackStr::<128>::new();
    let label = text::format_toast(entry.toast, snap.language, &mut label_buf);
    let mut fit_buf = StackStr::<128>::new();
    let (shown, _) =
        truncate_with_ellipsis(fonts, FontRole::UiMedium, 20.0, label, 296.0, &mut fit_buf);
    surface.draw_text(
        fonts,
        FontRole::UiMedium,
        20.0,
        shown,
        50.0,
        y + 71.0,
        faded.text_primary,
        None,
    );
    let dismiss_hovered = snap.hovered == Some(WristToastHit::DismissSlot(slot))
        || snap.pressed == Some(WristToastHit::DismissSlot(slot));
    let close_color = if dismiss_hovered {
        faded.danger
    } else {
        faded.text_secondary
    };
    surface.draw_icon(
        IconId::Close,
        DISMISS_X + (DISMISS_SIZE - 22.0) * 0.5,
        y + (DISMISS_SIZE - 22.0) * 0.5,
        22.0,
        2.2,
        close_color,
    );
}
