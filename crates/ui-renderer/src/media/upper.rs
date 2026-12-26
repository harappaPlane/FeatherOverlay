use domain::{ThemePalette, WristMediaHit};

use crate::text_fit::truncate_with_ellipsis;
use crate::wrist::text::{self, StackStr};
use crate::{FontCache, FontRole, GlassSurface, IconId, RectF};

use super::WristMediaRenderSnapshot;
use super::key::ARTWORK_BYTES;

const ART_X: f32 = 16.0;
const ART_Y: f32 = 14.0;
const ART_SIZE: f32 = 60.0;
const ART_RADIUS: f32 = 12.0;
const TEXT_X: f32 = 88.0;
const TEXT_MAX_WIDTH: f32 = 222.0;
const BUTTON_Y: f32 = 15.0;
const BUTTON_SIZE: f32 = 58.0;
const BUTTON_RADIUS: f32 = 16.0;
const BUTTON_X: [f32; 3] = [318.0, 380.0, 442.0];

pub(super) fn draw_upper(
    surface: &mut GlassSurface,
    snap: &WristMediaRenderSnapshot<'_>,
    palette: &ThemePalette,
    fonts: &mut FontCache,
) {
    draw_artwork(surface, snap.artwork_rgba_pm, palette);
    draw_text_lines(surface, snap, palette, fonts);
    let play_icon = if snap.is_playing {
        IconId::MediaPause
    } else {
        IconId::MediaPlay
    };
    draw_button(
        surface,
        snap,
        palette,
        WristMediaHit::Prev,
        IconId::MediaPrev,
        BUTTON_X[0],
    );
    draw_button(
        surface,
        snap,
        palette,
        WristMediaHit::PlayPause,
        play_icon,
        BUTTON_X[1],
    );
    draw_button(
        surface,
        snap,
        palette,
        WristMediaHit::Next,
        IconId::MediaNext,
        BUTTON_X[2],
    );
}

fn draw_artwork(surface: &mut GlassSurface, artwork: Option<&[u8]>, palette: &ThemePalette) {
    let rect = RectF::new(ART_X, ART_Y, ART_SIZE, ART_SIZE);
    if let Some(bytes) = artwork
        && bytes.len() == ARTWORK_BYTES
    {
        surface.draw_image_rgba_pm(rect, ART_RADIUS, bytes);
        return;
    }
    surface.draw_rounded_rect(rect, ART_RADIUS, palette.surface_muted, None);
    surface.draw_icon(
        IconId::Music,
        ART_X + 16.0,
        ART_Y + 16.0,
        28.0,
        2.2,
        palette.text_secondary,
    );
}

fn draw_text_lines(
    surface: &mut GlassSurface,
    snap: &WristMediaRenderSnapshot<'_>,
    palette: &ThemePalette,
    fonts: &mut FontCache,
) {
    let s = crate::i18n::strings(snap.language);
    let (title, artist) = if snap.has_session {
        (snap.title, snap.artist)
    } else {
        (s.not_playing.as_str(), s.waiting_for_media.as_str())
    };
    let mut title_buf = StackStr::<160>::new();
    let (title_shown, _) = truncate_with_ellipsis(
        fonts,
        FontRole::UiMedium,
        20.0,
        title,
        TEXT_MAX_WIDTH,
        &mut title_buf,
    );
    surface.draw_text(
        fonts,
        FontRole::UiMedium,
        20.0,
        title_shown,
        TEXT_X,
        46.0,
        palette.text_primary,
        None,
    );
    let mut artist_buf = StackStr::<160>::new();
    let (artist_shown, _) = truncate_with_ellipsis(
        fonts,
        FontRole::UiRegular,
        16.0,
        artist,
        TEXT_MAX_WIDTH,
        &mut artist_buf,
    );
    surface.draw_text(
        fonts,
        FontRole::UiRegular,
        16.0,
        artist_shown,
        TEXT_X,
        68.0,
        palette.text_secondary,
        None,
    );
}

fn draw_button(
    surface: &mut GlassSurface,
    snap: &WristMediaRenderSnapshot<'_>,
    palette: &ThemePalette,
    hit: WristMediaHit,
    icon: IconId,
    x: f32,
) {
    let hovered = snap.hovered == Some(hit);
    let pressed = snap.pressed == Some(hit);
    let fill = text::control_fill(pressed, hovered, palette);
    surface.draw_rounded_rect(
        RectF::new(x, BUTTON_Y, BUTTON_SIZE, BUTTON_SIZE),
        BUTTON_RADIUS,
        fill,
        None,
    );
    surface.draw_icon(
        icon,
        x + 15.0,
        BUTTON_Y + 15.0,
        28.0,
        2.2,
        palette.text_primary,
    );
}
