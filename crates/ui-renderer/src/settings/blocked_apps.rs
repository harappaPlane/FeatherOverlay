use domain::{
    SettingsHitTarget, SettingsRect, ThemePalette, blocked_app_unblock_rect, setting_row_rect,
};

use crate::text_fit::truncate_with_ellipsis;
use crate::wrist::text::StackStr;
use crate::{FontCache, FontRole, IconId};

use super::SettingsSnapshot;
use super::paint::{self, Painter};

pub(super) fn draw(
    p: &mut Painter<'_>,
    fonts: &mut FontCache,
    snap: &SettingsSnapshot<'_>,
    palette: &ThemePalette,
    strings: &crate::i18n::UiStrings,
    group_rect: SettingsRect,
) {
    if snap.blocked_apps.is_empty() {
        let row = setting_row_rect(group_rect, 0);
        p.text(
            fonts,
            FontRole::UiRegular,
            13.0,
            &strings.settings.blocked_apps_empty,
            row.x,
            row.y + 31.0,
            palette.text_secondary,
        );
        return;
    }
    for (idx, app) in snap.blocked_apps.iter().enumerate() {
        let row = setting_row_rect(group_rect, idx);
        let btn = blocked_app_unblock_rect(row);
        let max_w = (btn.x - row.x - 16.0).max(0.0);
        let mut buf = StackStr::<128>::new();
        let (shown, _) =
            truncate_with_ellipsis(fonts, FontRole::UiRegular, 14.0, app, max_w, &mut buf);
        p.text(
            fonts,
            FontRole::UiRegular,
            14.0,
            shown,
            row.x,
            row.y + 31.0,
            palette.text_primary,
        );
        draw_unblock_button(p, fonts, snap, palette, strings, btn, idx);
        if idx + 1 < snap.blocked_apps.len() {
            p.line(
                row.x,
                row.y + row.h - 0.5,
                row.x + row.w,
                row.y + row.h - 0.5,
                1.0,
                paint::with_alpha(palette.border, 0.8),
            );
        }
    }
}

fn draw_unblock_button(
    p: &mut Painter<'_>,
    fonts: &mut FontCache,
    snap: &SettingsSnapshot<'_>,
    palette: &ThemePalette,
    strings: &crate::i18n::UiStrings,
    btn: SettingsRect,
    idx: usize,
) {
    let hovered = snap.state.hovered == Some(SettingsHitTarget::UnblockApp(idx));
    let pressed = snap.state.pressed == Some(SettingsHitTarget::UnblockApp(idx));
    let fill = if pressed {
        palette.surface_pressed
    } else if hovered {
        palette.surface_hover
    } else {
        palette.surface
    };
    let stroke = if hovered || pressed {
        palette.border_hover
    } else {
        palette.border
    };
    p.rounded_box(btn, btn.h * 0.5, Some(fill), Some((stroke, 1.0)));
    let label = &strings.settings.unblock;
    let text_w = p.measure(fonts, FontRole::UiMedium, 13.0, label);
    let total = 14.0 + 6.0 + text_w;
    let sx = btn.x + (btn.w - total) * 0.5;
    let cy = btn.y + btn.h * 0.5;
    p.icon(IconId::Close, sx, cy - 7.0, 14.0, 1.7, palette.text_primary);
    p.text(
        fonts,
        FontRole::UiMedium,
        13.0,
        label,
        sx + 20.0,
        cy + 4.5,
        palette.text_primary,
    );
}
