use domain::{
    ControlKind, Rgba8, SettingId, SettingsHitTarget, SettingsRect, ThemePalette,
    segment_group_rect, segment_option_rect, setting_control_kind, setting_value_ratio,
    switch_rect,
};

use crate::i18n::UiStrings;
use crate::{FontCache, FontRole};

use super::paint::{self, Painter};
use super::{SettingsSnapshot, labels, slider};

/// Draws the interactive control owned by `id` within `row`.
#[allow(clippy::too_many_arguments)]
pub(super) fn draw(
    p: &mut Painter<'_>,
    fonts: &mut FontCache,
    snap: &SettingsSnapshot<'_>,
    palette: &ThemePalette,
    strings: &UiStrings,
    id: SettingId,
    row: SettingsRect,
    disabled: bool,
) {
    match setting_control_kind(id) {
        ControlKind::Switch => draw_switch(p, snap, palette, id, row, disabled),
        ControlKind::Segment { count } => {
            draw_segment(p, fonts, snap, palette, strings, id, row, count, disabled);
        }
        ControlKind::Slider { .. } => {
            let target = slider::SliderTarget { id, row, disabled };
            slider::draw(p, fonts, snap, palette, strings, target);
        }
    }
}

fn draw_switch(
    p: &mut Painter<'_>,
    snap: &SettingsSnapshot<'_>,
    palette: &ThemePalette,
    id: SettingId,
    row: SettingsRect,
    disabled: bool,
) {
    let rect = switch_rect(row);
    let on = setting_value_ratio(id, &snap.config) >= 0.5;
    let hovered = snap.state.hovered == Some(SettingsHitTarget::Toggle(id));
    let pressed = snap.state.pressed == Some(SettingsHitTarget::Toggle(id));
    let prev_alpha = p.alpha;
    if disabled {
        p.alpha = (prev_alpha * 0.4).clamp(0.0, 1.0);
    }
    let radius = rect.h * 0.5;
    if on {
        p.pill(rect.x, rect.y, rect.w, rect.h, palette.accent);
        if hovered || pressed {
            p.rounded_box(
                rect,
                radius,
                None,
                Some((paint::with_alpha(palette.accent_text, 0.55), 1.2)),
            );
        }
    } else {
        let fill = if pressed {
            palette.surface_pressed
        } else if hovered {
            palette.surface_hover
        } else {
            palette.surface_muted
        };
        let stroke = if hovered || pressed {
            palette.border_hover
        } else {
            palette.border
        };
        p.rounded_box(rect, radius, Some(fill), Some((stroke, 1.0)));
    }
    let thumb_r = 11.0;
    let cx = if on {
        rect.x + rect.w - 3.0 - thumb_r
    } else {
        rect.x + 3.0 + thumb_r
    };
    let cy = rect.y + rect.h * 0.5;
    p.circle(cx, cy, thumb_r, Rgba8::new(255, 255, 255, 255));
    p.alpha = prev_alpha;
}

#[allow(clippy::too_many_arguments)]
fn draw_segment(
    p: &mut Painter<'_>,
    fonts: &mut FontCache,
    snap: &SettingsSnapshot<'_>,
    palette: &ThemePalette,
    strings: &UiStrings,
    id: SettingId,
    row: SettingsRect,
    count: u8,
    disabled: bool,
) {
    if count == 0 {
        return;
    }
    let raw_ratio = setting_value_ratio(id, &snap.config);
    let ratio = if raw_ratio.is_finite() {
        raw_ratio.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let last = count.saturating_sub(1);
    let selected = ((ratio * f32::from(last)).round() as u8).min(last);
    let prev_alpha = p.alpha;
    if disabled {
        p.alpha = (prev_alpha * 0.4).clamp(0.0, 1.0);
    }
    let group = segment_group_rect(row, count);
    let container = SettingsRect {
        x: group.x - 3.0,
        y: group.y - 3.0,
        w: group.w + 6.0,
        h: group.h + 6.0,
    };
    p.rounded_box(container, 10.0, Some(palette.surface_muted), None);
    for idx in 0..count {
        let r = segment_option_rect(row, count, idx);
        let is_selected = idx == selected;
        let hovered = snap.state.hovered == Some(SettingsHitTarget::Segment(id, idx));
        let pressed = snap.state.pressed == Some(SettingsHitTarget::Segment(id, idx));
        let fill = if is_selected {
            let amount = if hovered || pressed { 0.28 } else { 0.22 };
            Some(paint::with_alpha(palette.accent, amount))
        } else if pressed {
            Some(palette.surface_pressed)
        } else if hovered {
            Some(palette.surface_hover)
        } else {
            None
        };
        let stroke = if is_selected && (hovered || pressed) {
            Some((palette.border_hover, 1.0))
        } else {
            None
        };
        if fill.is_some() || stroke.is_some() {
            p.rounded_box(r, 8.0, fill, stroke);
        }
        let label = labels::segment_label(id, idx, &strings.settings);
        if !label.is_empty() {
            let w = p.measure(fonts, FontRole::UiMedium, 13.0, label);
            let color = if is_selected || hovered {
                palette.text_primary
            } else {
                palette.text_secondary
            };
            p.text(
                fonts,
                FontRole::UiMedium,
                13.0,
                label,
                r.x + (r.w - w) * 0.5,
                r.y + r.h * 0.5 + 4.5,
                color,
            );
        }
    }
    p.alpha = prev_alpha;
}
