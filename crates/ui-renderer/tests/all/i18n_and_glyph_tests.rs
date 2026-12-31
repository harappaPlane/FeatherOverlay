use crate::common;

use common::palette_with;
use common::wrist_support::{clock, render_frame, snapshot};
use domain::{
    DESKTOP_BAR_TEX_HEIGHT, DESKTOP_BAR_TEX_WIDTH, Language, ThemePalette, WRIST_TEX_HEIGHT,
    WRIST_TEX_WIDTH,
};
use ui_renderer::i18n;
use ui_renderer::{
    DesktopBarRenderSnapshot, DesktopBarRenderer, DirtyRect, FontCache, FontRole, WristRenderer,
};

#[test]
fn all_locale_characters_have_regular_and_medium_glyphs() {
    let fonts = FontCache::new();
    for lang in [Language::Ja, Language::En] {
        let texts = i18n::strings(lang).all_texts();
        let mut checked = 0usize;
        for text in texts {
            for ch in text.chars().filter(|ch| !ch.is_whitespace()) {
                assert!(
                    fonts.has_glyph(FontRole::UiRegular, ch),
                    "{lang:?} missing Regular glyph {ch:?} (U+{:04X})",
                    ch as u32
                );
                assert!(
                    fonts.has_glyph(FontRole::UiMedium, ch),
                    "{lang:?} missing Medium glyph {ch:?} (U+{:04X})",
                    ch as u32
                );
                checked += 1;
            }
        }
        assert!(checked > 0, "{lang:?}: no locale characters were checked");
    }
}

#[test]
fn locale_tables_are_complete_and_language_labels_differ() {
    let (ja, en) = (i18n::strings(Language::Ja), i18n::strings(Language::En));
    let (ja_texts, en_texts) = (ja.all_texts(), en.all_texts());
    assert_eq!(ja_texts.len(), en_texts.len(), "ja/en key parity");
    assert!(ja_texts.len() >= 7, "all 7 weekdays must be included");
    for text in ja_texts.iter().chain(&en_texts) {
        assert!(!text.is_empty(), "locale contains an empty string");
    }
    let ja_wd = ["日", "月", "火", "水", "木", "金", "土"];
    let en_wd = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
    assert!(ja_wd.iter().all(|wd| ja_texts.contains(wd)), "ja weekdays");
    assert!(en_wd.iter().all(|wd| en_texts.contains(wd)), "en weekdays");
    assert!(!ja.language_label.is_empty() && !en.language_label.is_empty());
    assert_ne!(ja.language_label, en.language_label);
    assert_ne!(ja.not_playing, en.not_playing);
    assert_ne!(ja.waiting_for_media, en.waiting_for_media);
    assert_ne!(ja.clear_all, en.clear_all);
}

#[test]
fn wrist_home_switch_language_redraws_full_and_restores_exact_pixels() {
    let palette = palette_with("charcoal", false, 1.0);
    let mut fonts = FontCache::new();
    let full = DirtyRect::full(WRIST_TEX_WIDTH, WRIST_TEX_HEIGHT);
    let mut renderer = WristRenderer::new();
    let mut snap = snapshot(clock(12, 34));
    snap.language = Language::Ja;
    let (ja_frame, ja_dirty) = render_frame(&mut renderer, &snap, &palette, &mut fonts);
    assert_eq!(ja_dirty, full);
    snap.language = Language::En;
    let (en_frame, en_dirty) = render_frame(&mut renderer, &snap, &palette, &mut fonts);
    assert_eq!(en_dirty, full, "Ja -> En must full redraw");
    assert_ne!(ja_frame, en_frame, "language must change wrist pixels");
    snap.language = Language::Ja;
    let (again, back_dirty) = render_frame(&mut renderer, &snap, &palette, &mut fonts);
    assert_eq!(back_dirty, full, "En -> Ja must full redraw");
    assert_eq!(again, ja_frame, "language switch must not drift");
    assert_eq!(renderer.render_count(), 3);
}

fn bar_snapshot(language: Language) -> DesktopBarRenderSnapshot {
    DesktopBarRenderSnapshot {
        window_id: 0,
        locked: false,
        settings_open: true,
        current_monitor_idx: 0,
        monitor_count: 3,
        fps: 30,
        opacity_percent: 100,
        hovered: None,
        pressed: None,
        language,
        radial_open: false,
        radial_selected: None,
        radial_deadzone_px: domain::RADIAL_DEADZONE_DEFAULT_PX,
    }
}

fn render_bar_full(
    renderer: &mut DesktopBarRenderer,
    snap: &DesktopBarRenderSnapshot,
    palette: &ThemePalette,
    fonts: &mut FontCache,
) -> Vec<u8> {
    let out = renderer.render(snap, palette, fonts);
    let full = DirtyRect::full(DESKTOP_BAR_TEX_WIDTH, DESKTOP_BAR_TEX_HEIGHT);
    assert_eq!(out.dirty, full);
    out.pixels_rgba_pm.to_vec()
}

#[test]
fn desktop_bar_switch_language_redraws_full_and_changes_pixels() {
    let palette = palette_with("charcoal", false, 1.0);
    let mut fonts = FontCache::new();
    let mut renderer = DesktopBarRenderer::new();
    let mut snap = bar_snapshot(Language::Ja);
    let ja_frame = render_bar_full(&mut renderer, &snap, &palette, &mut fonts);
    snap.language = Language::En;
    let en_frame = render_bar_full(&mut renderer, &snap, &palette, &mut fonts);
    assert_ne!(ja_frame, en_frame, "bar language pixels");
    snap.language = Language::Ja;
    let restored = render_bar_full(&mut renderer, &snap, &palette, &mut fonts);
    assert_eq!(restored, ja_frame, "bar language drift");
    assert_eq!(renderer.render_count(), 3);
}

#[test]
fn font_cache_reports_missing_glyphs_for_unsupported_characters() {
    let fonts = FontCache::new();
    for role in [FontRole::UiRegular, FontRole::UiMedium] {
        for ch in ['\u{10FFFF}', '\u{E000}'] {
            assert!(
                !fonts.has_glyph(role, ch),
                "{role:?} unexpectedly reports glyph for {ch:?}"
            );
        }
    }
    assert!(fonts.has_glyph(FontRole::ClockLight, '0'));
    assert!(fonts.has_glyph(FontRole::ClockLight, ':'));
    for ch in ['A', 'あ'] {
        assert!(
            !fonts.has_glyph(FontRole::ClockLight, ch),
            "ClockLight unexpectedly reports glyph for {ch:?}"
        );
    }
}
