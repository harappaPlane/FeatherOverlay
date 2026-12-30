use domain::{
    MAX_MONITORS, SETTINGS_CONTENT_VIEWPORT, SETTINGS_CONTENT_X, SettingsCategory,
    SettingsHitTarget, ThemePalette, category_reset_button_rect, max_scroll_offset,
    visit_category_layout,
};

use crate::i18n::UiStrings;
use crate::{FontCache, FontRole, IconId};

use super::paint::{self, Painter};
use super::{SettingsSnapshot, content_groups, labels};

pub(super) fn draw(
    p: &mut Painter<'_>,
    snap: &SettingsSnapshot<'_>,
    palette: &ThemePalette,
    fonts: &mut FontCache,
    strings: &UiStrings,
) {
    let st = &snap.state;
    let cat = st.active_category;
    let monitor_count = snap.monitors.len().min(MAX_MONITORS);
    let blocked_count = st.blocked_apps_count;
    visit_category_layout(
        cat,
        st.theme_count,
        monitor_count,
        blocked_count,
        &snap.config,
        st.scroll_offset,
        |idx, group, rect| {
            content_groups::draw_group(p, fonts, snap, palette, strings, idx, group, rect);
        },
    );
    draw_reset_button(
        p,
        fonts,
        snap,
        palette,
        strings,
        cat,
        monitor_count,
        blocked_count,
    );
    draw_scrollbar(p, snap, palette, cat, monitor_count, blocked_count);
}

pub(super) fn draw_header(
    p: &mut Painter<'_>,
    snap: &SettingsSnapshot<'_>,
    palette: &ThemePalette,
    fonts: &mut FontCache,
    strings: &UiStrings,
) {
    let cat = snap.state.active_category;
    let vp = SETTINGS_CONTENT_VIEWPORT;
    let title = labels::category_title(cat, &strings.settings);
    let subtitle = labels::category_subtitle(cat, &strings.settings);
    p.text(
        fonts,
        FontRole::UiMedium,
        21.0,
        title,
        SETTINGS_CONTENT_X,
        40.0,
        palette.text_primary,
    );
    p.text(
        fonts,
        FontRole::UiRegular,
        12.0,
        subtitle,
        SETTINGS_CONTENT_X,
        61.0,
        palette.text_secondary,
    );
    p.line(vp.x, vp.y, vp.x + vp.w, vp.y, 1.0, palette.border);
}

#[allow(clippy::too_many_arguments)]
fn draw_reset_button(
    p: &mut Painter<'_>,
    fonts: &mut FontCache,
    snap: &SettingsSnapshot<'_>,
    palette: &ThemePalette,
    strings: &UiStrings,
    cat: SettingsCategory,
    monitor_count: usize,
    blocked_count: usize,
) {
    let st = &snap.state;
    let rect = category_reset_button_rect(
        cat,
        st.theme_count,
        monitor_count,
        blocked_count,
        &snap.config,
        st.scroll_offset,
    );
    let hovered = st.hovered == Some(SettingsHitTarget::ResetCategory(cat));
    let pressed = st.pressed == Some(SettingsHitTarget::ResetCategory(cat));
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
    p.rounded_box(rect, 12.0, Some(fill), Some((stroke, 1.0)));
    p.icon(
        IconId::RotateCcw,
        rect.x + 14.0,
        rect.y + 14.0,
        16.0,
        1.7,
        palette.danger,
    );
    p.text(
        fonts,
        FontRole::UiMedium,
        14.0,
        &strings.settings.reset_category,
        rect.x + 38.0,
        rect.y + 27.0,
        palette.danger,
    );
}

fn draw_scrollbar(
    p: &mut Painter<'_>,
    snap: &SettingsSnapshot<'_>,
    palette: &ThemePalette,
    cat: SettingsCategory,
    monitor_count: usize,
    blocked_count: usize,
) {
    let st = &snap.state;
    let max_scroll = max_scroll_offset(
        cat,
        st.theme_count,
        monitor_count,
        blocked_count,
        &snap.config,
    );
    if !max_scroll.is_finite() || max_scroll <= 0.0 {
        return;
    }
    let scroll = if st.scroll_offset.is_finite() {
        st.scroll_offset.clamp(0.0, max_scroll)
    } else {
        0.0
    };
    let vp = SETTINGS_CONTENT_VIEWPORT;
    let thumb_h = (vp.h * vp.h / (vp.h + max_scroll)).clamp(28.0, vp.h);
    let thumb_y = vp.y + (vp.h - thumb_h) * (scroll / max_scroll);
    p.pill(
        vp.x + vp.w - 16.0,
        thumb_y,
        4.0,
        thumb_h,
        paint::with_alpha(palette.text_secondary, 0.35),
    );
}
