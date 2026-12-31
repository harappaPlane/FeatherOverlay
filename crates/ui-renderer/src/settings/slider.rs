use domain::{
    Rgba8, SettingId, SettingsHitTarget, SettingsRect, ThemePalette, setting_value_ratio,
    slider_track_rect,
};

use crate::i18n::UiStrings;
use crate::{FontCache, FontRole};

use super::SettingsSnapshot;
use super::paint::{self, Painter};
use super::value_fmt::{self, ValueBuf};

pub(super) struct SliderTarget {
    pub(super) id: SettingId,
    pub(super) row: SettingsRect,
    pub(super) disabled: bool,
}

pub(super) fn draw(
    p: &mut Painter<'_>,
    fonts: &mut FontCache,
    snap: &SettingsSnapshot<'_>,
    palette: &ThemePalette,
    strings: &UiStrings,
    target: SliderTarget,
) {
    let SliderTarget { id, row, disabled } = target;
    let track = slider_track_rect(row);
    let raw_ratio = setting_value_ratio(id, &snap.config);
    let ratio = if raw_ratio.is_finite() {
        raw_ratio.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let hovered = snap.state.hovered == Some(SettingsHitTarget::Slider(id));
    let active = snap.state.active_slider == Some(id)
        || snap.state.pressed == Some(SettingsHitTarget::Slider(id));
    let prev_alpha = p.alpha;
    if disabled {
        p.alpha = (prev_alpha * 0.4).clamp(0.0, 1.0);
    }
    let mut buf = ValueBuf::new();
    let lang = snap.config.ui.language;
    let value_text = value_fmt::format_value(id, &snap.config, &strings.settings, lang, &mut buf);
    let value_w = p.measure(fonts, FontRole::UiRegular, 13.0, value_text);
    p.text(
        fonts,
        FontRole::UiRegular,
        13.0,
        value_text,
        track.x - 16.0 - value_w,
        row.y + 31.0,
        palette.text_secondary,
    );
    let track_bg = paint::with_alpha(palette.text_secondary, 0.25);
    p.pill_progress(track, ratio, track_bg, palette.accent);
    let kx = track.x + track.w * ratio;
    let ky = track.y + track.h * 0.5;
    let knob_r = if hovered || active { 10.0 } else { 9.0 };
    p.circle(kx, ky, knob_r, Rgba8::new(255, 255, 255, 255));
    p.stroke_circle(kx, ky, knob_r, 1.0, Rgba8::new(0, 0, 0, 36));
    if hovered || active {
        p.stroke_circle(
            kx,
            ky,
            knob_r + 2.5,
            1.2,
            paint::with_alpha(palette.accent, 0.55),
        );
    }
    p.alpha = prev_alpha;
}
