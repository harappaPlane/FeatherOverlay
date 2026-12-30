use domain::{ThemePalette, WristMediaHit};

use crate::wrist::text::with_alpha;
use crate::{GlassSurface, RectF};

use super::WristMediaRenderSnapshot;

const SEEK_X: f32 = 22.0;
const SEEK_Y: f32 = 96.0;
const SEEK_WIDTH: f32 = 468.0;

pub(super) fn seek_ratio(snap: &WristMediaRenderSnapshot<'_>) -> f32 {
    if !snap.has_session {
        return 0.0;
    }
    if snap.can_seek
        && let Some(WristMediaHit::SeekBar(r)) = snap.pressed
        && r.is_finite()
    {
        return r.clamp(0.0, 1.0);
    }
    if snap.duration_secs == 0 {
        return 0.0;
    }
    (snap.position_secs as f32 / snap.duration_secs as f32).clamp(0.0, 1.0)
}

pub(super) fn draw_seek(
    surface: &mut GlassSurface,
    snap: &WristMediaRenderSnapshot<'_>,
    palette: &ThemePalette,
) {
    let active = snap.can_seek
        && (matches!(snap.hovered, Some(WristMediaHit::SeekBar(_)))
            || matches!(snap.pressed, Some(WristMediaHit::SeekBar(_))));
    let height = if active { 6.0 } else { 4.0 };
    let rect = RectF::new(SEEK_X, SEEK_Y, SEEK_WIDTH, height);
    let ratio = seek_ratio(snap);
    let (track, fill) = if snap.can_seek {
        (palette.surface_muted, palette.accent)
    } else {
        (
            with_alpha(palette.surface_muted, 0.65),
            with_alpha(palette.text_secondary, 0.65),
        )
    };
    surface.draw_pill_progress(rect, ratio, track, fill);
    if active {
        let cx = SEEK_X + SEEK_WIDTH * ratio;
        let cy = SEEK_Y + height * 0.5;
        surface.draw_circle(cx, cy, 6.0, palette.accent);
    }
}
