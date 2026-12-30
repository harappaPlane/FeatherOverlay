use domain::{
    SETTINGS_CARD_PAD_X, SETTINGS_CARD_PAD_Y, SETTINGS_CARD_RADIUS, SettingFooterKind,
    SettingGroupDef, SettingGroupKind, SettingId, SettingsRect, ThemePalette, group_footer_visible,
    group_tiles_top, is_setting_disabled, setting_row_rect,
};

use crate::i18n::UiStrings;
use crate::{FontCache, FontRole};

use super::paint::{self, Painter};
use super::{SettingsSnapshot, blocked_apps, controls, labels, monitor_grid, theme_grid};

#[allow(clippy::too_many_arguments)]
pub(super) fn draw_group(
    p: &mut Painter<'_>,
    fonts: &mut FontCache,
    snap: &SettingsSnapshot<'_>,
    palette: &ThemePalette,
    strings: &UiStrings,
    group_index: usize,
    group: &SettingGroupDef,
    rect: SettingsRect,
) {
    p.rounded_box(
        rect,
        SETTINGS_CARD_RADIUS,
        Some(palette.surface_muted),
        Some((palette.border, 1.0)),
    );
    let title = labels::group_title(snap.state.active_category, group_index, &strings.settings);
    p.text(
        fonts,
        FontRole::UiMedium,
        13.0,
        title,
        rect.x + SETTINGS_CARD_PAD_X,
        rect.y + SETTINGS_CARD_PAD_Y + 24.0,
        palette.text_secondary,
    );
    match group.kind {
        SettingGroupKind::Settings(ids) => {
            draw_setting_rows(p, fonts, snap, palette, strings, rect, ids);
        }
        SettingGroupKind::ThemePicker => {
            theme_grid::draw(p, fonts, snap, palette, group_tiles_top(rect));
        }
        SettingGroupKind::MonitorPicker => {
            monitor_grid::draw(p, fonts, snap, palette, strings, group_tiles_top(rect));
        }
        SettingGroupKind::BlockedApps => {
            blocked_apps::draw(p, fonts, snap, palette, strings, rect);
        }
    }
    if let Some(footer) = group.footer
        && group_footer_visible(Some(footer), &snap.config)
    {
        draw_footer(p, fonts, palette, strings, footer, rect);
    }
}

fn draw_setting_rows(
    p: &mut Painter<'_>,
    fonts: &mut FontCache,
    snap: &SettingsSnapshot<'_>,
    palette: &ThemePalette,
    strings: &UiStrings,
    rect: SettingsRect,
    ids: &[SettingId],
) {
    for (row_idx, &id) in ids.iter().enumerate() {
        let row = setting_row_rect(rect, row_idx);
        let disabled = is_setting_disabled(id, &snap.config);
        let label = labels::setting_label(id, &strings.settings);
        let color = if disabled {
            paint::with_alpha(palette.text_primary, 0.4)
        } else {
            palette.text_primary
        };
        p.text(
            fonts,
            FontRole::UiRegular,
            14.0,
            label,
            row.x,
            row.y + 31.0,
            color,
        );
        controls::draw(p, fonts, snap, palette, strings, id, row, disabled);
        if row_idx + 1 < ids.len() {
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

fn draw_footer(
    p: &mut Painter<'_>,
    fonts: &mut FontCache,
    palette: &ThemePalette,
    strings: &UiStrings,
    kind: SettingFooterKind,
    rect: SettingsRect,
) {
    let (text, color) = match kind {
        SettingFooterKind::ReduceTransparencyNote => (
            &strings.settings.reduce_transparency_note,
            palette.text_secondary,
        ),
        SettingFooterKind::WristDisabledWarning => {
            (&strings.settings.wrist_disabled_warning, palette.warning)
        }
    };
    p.text(
        fonts,
        FontRole::UiRegular,
        12.0,
        text,
        rect.x + 4.0,
        rect.y + rect.h + 18.0,
        color,
    );
}
