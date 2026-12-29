use domain::{ThemePalette, WristToastHit};

use crate::wrist::text::with_alpha;

use super::WristToastRenderSnapshot;

pub(super) fn slot_active(snap: &WristToastRenderSnapshot<'_>, slot: usize) -> bool {
    let card = Some(WristToastHit::Card(slot));
    let dismiss = Some(WristToastHit::DismissSlot(slot));
    snap.hovered == card
        || snap.pressed == card
        || snap.hovered == dismiss
        || snap.pressed == dismiss
}

pub(super) fn dismiss_active(snap: &WristToastRenderSnapshot<'_>, slot: usize) -> bool {
    let dismiss = Some(WristToastHit::DismissSlot(slot));
    snap.hovered == dismiss || snap.pressed == dismiss
}

pub(super) fn scale_palette(palette: &ThemePalette, opacity: f32) -> ThemePalette {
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
