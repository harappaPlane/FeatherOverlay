use domain::{
    BORDER_WIDTH_PX, BUTTON_RADIUS_PX, DESKTOP_FPS_PRESETS, DesktopBarAction, MAX_MONITORS,
    MAX_OPACITY_PERCENT, MIN_OPACITY_PERCENT, OPACITY_SLIDER_TRACK_PX, ThemePalette,
    fps_chip_px_rect, monitor_chip_px_rect,
};

use crate::{FontCache, FontRole, GlassSurface};

use super::draw::{border_stroke, control_fill, inset_rect};
use super::{DesktopBarRenderSnapshot, rect_from_tuple};

/// Pixel rectangle covering the opacity header (`透過度` + `%`) and the full slider + knob.
pub(super) const OPACITY_SECTION_PX: (u32, u32, u32, u32) = (32, 380, 576, 84);

const MONITOR_LABELS: [&str; MAX_MONITORS] = ["1", "2", "3", "4", "5", "6", "7", "8"];
const FPS_LABELS: [&str; 3] = ["30", "60", "90"];

#[derive(Clone, Copy)]
struct ChipState {
    selected: bool,
    hovered: bool,
    pressed: bool,
}

pub(super) fn clamp_opacity(pct: u8) -> u8 {
    pct.clamp(MIN_OPACITY_PERCENT, MAX_OPACITY_PERCENT)
}

fn format_percent(pct: u8, buf: &mut [u8; 4]) -> &str {
    let n = if pct >= 100 {
        buf[..3].copy_from_slice(b"100");
        3
    } else if pct >= 10 {
        buf[0] = b'0' + (pct / 10);
        buf[1] = b'0' + (pct % 10);
        2
    } else {
        buf[0] = b'0' + pct;
        1
    };
    buf[n] = b'%';
    core::str::from_utf8(&buf[..=n]).unwrap_or("100%")
}

fn draw_section_title(
    surface: &mut GlassSurface,
    fonts: &mut FontCache,
    palette: &ThemePalette,
    title: &str,
    baseline_y: f32,
) {
    surface.draw_text(
        fonts,
        FontRole::UiMedium,
        18.0,
        title,
        32.0,
        baseline_y,
        palette.text_secondary,
        None,
    );
}

pub(super) fn draw_popover(
    surface: &mut GlassSurface,
    snap: &DesktopBarRenderSnapshot,
    palette: &ThemePalette,
    fonts: &mut FontCache,
) {
    let s = crate::i18n::strings(snap.language);
    draw_section_title(surface, fonts, palette, &s.bar_monitor, 132.0);
    for idx in 0..snap.monitor_count.min(MAX_MONITORS) {
        draw_monitor_chip(surface, snap, palette, fonts, idx);
    }
    draw_section_title(surface, fonts, palette, &s.bar_fps, 300.0);
    for idx in 0..DESKTOP_FPS_PRESETS.len() {
        draw_fps_chip(surface, snap, palette, fonts, idx);
    }
    draw_opacity_section(surface, snap, palette, fonts);
}

fn draw_chip(
    surface: &mut GlassSurface,
    raw_rect: (u32, u32, u32, u32),
    state: ChipState,
    label: &str,
    palette: &ThemePalette,
    fonts: &mut FontCache,
) {
    let rf = inset_rect(raw_rect);
    let (fill, stroke, text_color, shadow) = if state.selected {
        (
            palette.accent,
            Some((palette.accent, BORDER_WIDTH_PX)),
            palette.accent_text,
            None,
        )
    } else {
        (
            control_fill(state.pressed, state.hovered, palette),
            border_stroke(state.hovered || state.pressed, palette),
            palette.text_primary,
            (palette.text_shadow.a() > 0).then_some(palette.text_shadow),
        )
    };
    surface.draw_rounded_rect(rf, BUTTON_RADIUS_PX, fill, stroke);
    let px = 22.0;
    let w = fonts.measure_text(FontRole::UiMedium, px, label);
    let x = rf.x + (rf.width - w) * 0.5;
    let baseline_y = rf.y + rf.height * 0.5 + px * 0.34;
    surface.draw_text(
        fonts,
        FontRole::UiMedium,
        px,
        label,
        x,
        baseline_y,
        text_color,
        shadow,
    );
}

pub(super) fn draw_monitor_chip(
    surface: &mut GlassSurface,
    snap: &DesktopBarRenderSnapshot,
    palette: &ThemePalette,
    fonts: &mut FontCache,
    idx: usize,
) {
    let (Some(rect), Some(&label)) = (monitor_chip_px_rect(idx), MONITOR_LABELS.get(idx)) else {
        return;
    };
    let action = DesktopBarAction::SelectMonitor(idx);
    let state = ChipState {
        selected: snap.current_monitor_idx == idx,
        hovered: snap.hovered == Some(action),
        pressed: snap.pressed == Some(action),
    };
    draw_chip(surface, rect, state, label, palette, fonts);
}

pub(super) fn draw_fps_chip(
    surface: &mut GlassSurface,
    snap: &DesktopBarRenderSnapshot,
    palette: &ThemePalette,
    fonts: &mut FontCache,
    idx: usize,
) {
    let (Some(&fps), Some(rect), Some(&label)) = (
        DESKTOP_FPS_PRESETS.get(idx),
        fps_chip_px_rect(idx),
        FPS_LABELS.get(idx),
    ) else {
        return;
    };
    let action = DesktopBarAction::SetFps(fps);
    let state = ChipState {
        selected: snap.fps == fps,
        hovered: snap.hovered == Some(action),
        pressed: snap.pressed == Some(action),
    };
    draw_chip(surface, rect, state, label, palette, fonts);
}

pub(super) fn draw_opacity_section(
    surface: &mut GlassSurface,
    snap: &DesktopBarRenderSnapshot,
    palette: &ThemePalette,
    fonts: &mut FontCache,
) {
    let pct = clamp_opacity(snap.opacity_percent);
    let span = f32::from(MAX_OPACITY_PERCENT - MIN_OPACITY_PERCENT);
    let ratio = f32::from(pct - MIN_OPACITY_PERCENT) / span;
    let s = crate::i18n::strings(snap.language);
    draw_section_title(surface, fonts, palette, &s.bar_opacity, 402.0);
    let mut buf = [0u8; 4];
    let pct_str = format_percent(pct, &mut buf);
    let text_w = fonts.measure_text(FontRole::UiMedium, 18.0, pct_str);
    surface.draw_text(
        fonts,
        FontRole::UiMedium,
        18.0,
        pct_str,
        608.0 - text_w,
        402.0,
        palette.text_primary,
        None,
    );

    let track = rect_from_tuple(OPACITY_SLIDER_TRACK_PX);
    let hovered = matches!(snap.hovered, Some(DesktopBarAction::SetOpacityPercent(_)));
    let pressed = matches!(snap.pressed, Some(DesktopBarAction::SetOpacityPercent(_)));
    if hovered || pressed {
        let cx = track.x + track.width * ratio.clamp(0.0, 1.0);
        let cy = track.y + track.height * 0.5;
        let halo_r = (track.height * 0.75).max(2.0) + 3.0;
        surface.draw_circle(cx, cy, halo_r, control_fill(pressed, hovered, palette));
    }
    surface.draw_slider(track, ratio, palette);
}
