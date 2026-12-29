use domain::ThemePalette;

use crate::text_fit::{truncate_with_ellipsis, wrap_two_lines_with_ellipsis};
use crate::wrist::text::{StackStr, with_alpha};
use crate::{FontCache, FontRole, GlassSurface};

use super::card_text::{TEXT_MAX_WIDTH, TEXT_X};

const TITLE_BASELINE: f32 = 32.0;
const SUBTITLE_BASELINE: f32 = 56.0;
const BODY_FIRST_WITH_SUBTITLE: f32 = 79.0;
const BODY_SECOND_WITH_SUBTITLE: f32 = 101.0;
const BODY_FIRST_NO_SUBTITLE: f32 = 62.0;
const BODY_SECOND_NO_SUBTITLE: f32 = 84.0;
const TITLE_GAP: f32 = 8.0;

pub(super) fn draw_title(
    surface: &mut GlassSurface,
    faded: &ThemePalette,
    fonts: &mut FontCache,
    title: &str,
    right_reserved_x: f32,
    y: f32,
) {
    let max_w = (right_reserved_x - TEXT_X - TITLE_GAP).max(0.0);
    let mut title_buf = StackStr::<256>::new();
    let (shown, _) = truncate_with_ellipsis(
        fonts,
        FontRole::UiMedium,
        18.0,
        title,
        max_w,
        &mut title_buf,
    );
    if !shown.is_empty() {
        surface.draw_text(
            fonts,
            FontRole::UiMedium,
            18.0,
            shown,
            TEXT_X,
            y + TITLE_BASELINE,
            faded.text_primary,
            None,
        );
    }
}

pub(super) fn draw_subtitle(
    surface: &mut GlassSurface,
    faded: &ThemePalette,
    fonts: &mut FontCache,
    title: &str,
    subtitle: &str,
    y: f32,
) -> bool {
    if subtitle.is_empty() || subtitle == title {
        return false;
    }
    let mut sub_buf = StackStr::<256>::new();
    let (shown, _) = truncate_with_ellipsis(
        fonts,
        FontRole::UiMedium,
        15.0,
        subtitle,
        TEXT_MAX_WIDTH,
        &mut sub_buf,
    );
    if !shown.is_empty() {
        surface.draw_text(
            fonts,
            FontRole::UiMedium,
            15.0,
            shown,
            TEXT_X,
            y + SUBTITLE_BASELINE,
            with_alpha(faded.text_primary, 0.88),
            None,
        );
    }
    true
}

pub(super) fn draw_body(
    surface: &mut GlassSurface,
    faded: &ThemePalette,
    fonts: &mut FontCache,
    body: &str,
    y: f32,
    subtitle_shown: bool,
) {
    if body.is_empty() {
        return;
    }
    let (first, second) = if subtitle_shown {
        (y + BODY_FIRST_WITH_SUBTITLE, y + BODY_SECOND_WITH_SUBTITLE)
    } else {
        (y + BODY_FIRST_NO_SUBTITLE, y + BODY_SECOND_NO_SUBTITLE)
    };
    let mut line1 = StackStr::<512>::new();
    let mut line2 = StackStr::<512>::new();
    let (l1, l2) = wrap_two_lines_with_ellipsis(
        fonts,
        FontRole::UiRegular,
        15.0,
        body,
        TEXT_MAX_WIDTH,
        &mut line1,
        &mut line2,
    );
    if !l1.is_empty() {
        surface.draw_text(
            fonts,
            FontRole::UiRegular,
            15.0,
            l1,
            TEXT_X,
            first,
            faded.text_secondary,
            None,
        );
    }
    if !l2.is_empty() {
        surface.draw_text(
            fonts,
            FontRole::UiRegular,
            15.0,
            l2,
            TEXT_X,
            second,
            faded.text_secondary,
            None,
        );
    }
}
