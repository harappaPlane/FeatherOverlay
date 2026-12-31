use core::fmt::Write;

use domain::{MAX_MONITORS, SettingsHitTarget, ThemePalette, monitor_tile_rect};

use crate::i18n::UiStrings;
use crate::wrist::text::StackStr;
use crate::{FontCache, FontRole};

use super::SettingsSnapshot;
use super::paint::{self, Painter};

#[allow(clippy::too_many_arguments)]
pub(super) fn draw(
    p: &mut Painter<'_>,
    fonts: &mut FontCache,
    snap: &SettingsSnapshot<'_>,
    palette: &ThemePalette,
    strings: &UiStrings,
    top_y: f32,
) {
    let count = snap.monitors.len().min(MAX_MONITORS);
    for (idx, mon) in snap.monitors.iter().take(count).enumerate() {
        let tile = monitor_tile_rect(idx, count, top_y);
        let active = snap.config.display.initial_monitor == idx;
        let hovered = snap.state.hovered == Some(SettingsHitTarget::MonitorTile(idx));
        let pressed = snap.state.pressed == Some(SettingsHitTarget::MonitorTile(idx));
        let (fill, stroke) = if active {
            (
                paint::with_alpha(palette.accent, 0.12),
                paint::with_alpha(palette.accent, 0.55),
            )
        } else if pressed {
            (palette.surface_pressed, palette.border_hover)
        } else if hovered {
            (palette.surface_hover, palette.border_hover)
        } else {
            (palette.surface, palette.border)
        };
        p.rounded_box(tile, 12.0, Some(fill), Some((stroke, 1.0)));
        let mut num_buf = StackStr::<8>::new();
        let _ = write!(&mut num_buf, "#{}", idx + 1);
        p.text(
            fonts,
            FontRole::UiRegular,
            12.0,
            num_buf.as_str(),
            tile.x + 14.0,
            tile.y + 22.0,
            palette.text_secondary,
        );
        let mut res_buf = StackStr::<24>::new();
        let _ = write!(&mut res_buf, "{}×{}", mon.width.max(0), mon.height.max(0));
        p.text(
            fonts,
            FontRole::UiMedium,
            14.0,
            res_buf.as_str(),
            tile.x + 14.0,
            tile.y + 50.0,
            palette.text_primary,
        );
        if mon.is_primary {
            let badge = &strings.settings.primary_badge;
            let bw = p.measure(fonts, FontRole::UiMedium, 11.0, badge);
            let dot_x = tile.x + tile.w - 16.0;
            p.text(
                fonts,
                FontRole::UiMedium,
                11.0,
                badge,
                dot_x - 6.0 - bw,
                tile.y + 22.0,
                palette.accent,
            );
            p.circle(dot_x, tile.y + 18.0, 3.0, palette.accent);
        }
    }
}
