use domain::{ThemePalette, ToastKind, WristToastEntry};

use crate::wrist::text::{self, StackStr};
use crate::{FontCache, FontRole, GlassSurface, IconId};

use super::super::WristToastRenderSnapshot;
use super::{card_body, format, style};

pub(super) const TEXT_X: f32 = 76.0;
pub(super) const TEXT_MAX_WIDTH: f32 = 316.0;
const TIME_RIGHT_X: f32 = 390.0;
const TIME_BASELINE: f32 = 30.0;
const DISMISS_X: f32 = 364.0;
const DISMISS_SIZE: f32 = 44.0;
const CLOSE_SIZE: f32 = 22.0;
const CLOSE_STROKE: f32 = 2.2;

#[allow(clippy::too_many_arguments)]
pub(super) fn draw_text_column(
    surface: &mut GlassSurface,
    snap: &WristToastRenderSnapshot<'_>,
    faded: &ThemePalette,
    fonts: &mut FontCache,
    slot: usize,
    entry: WristToastEntry,
    y: f32,
    active: bool,
) {
    let s = crate::i18n::strings(snap.language);
    let mut notice_buf = StackStr::<128>::new();
    let notice_text = match entry.toast.kind {
        ToastKind::Notice(_) => text::format_toast(entry.toast, snap.language, &mut notice_buf),
        _ => "",
    };
    let mut low_body_buf = StackStr::<64>::new();
    let (title, subtitle, body) = match entry.toast.kind {
        ToastKind::Windows { .. } => match snap.windows_cards[slot] {
            Some(card) => (card.title, card.subtitle, card.body),
            None => ("", "", ""),
        },
        ToastKind::LowBattery { role, percent } => (
            s.low_battery_title.as_str(),
            s.low_battery_subtitle.as_str(),
            format::format_low_battery_body(role, percent, snap.language, &mut low_body_buf),
        ),
        ToastKind::Notice(_) => (notice_text, "", notice_text),
    };
    let elapsed = snap.now_ms.saturating_sub(entry.received_at_ms);
    let mut time_buf = StackStr::<24>::new();
    let time_text = format::format_relative_time(elapsed, snap.language, &mut time_buf);
    let time_w = fonts.measure_text(FontRole::UiRegular, 14.0, time_text);
    let right_reserved_x = if active {
        let close_color = if style::dismiss_active(snap, slot) {
            faded.danger
        } else {
            faded.text_secondary
        };
        let offset = (DISMISS_SIZE - CLOSE_SIZE) * 0.5;
        surface.draw_icon(
            IconId::Close,
            DISMISS_X + offset,
            y + offset,
            CLOSE_SIZE,
            CLOSE_STROKE,
            close_color,
        );
        DISMISS_X
    } else {
        let time_x = TIME_RIGHT_X - time_w;
        surface.draw_text(
            fonts,
            FontRole::UiRegular,
            14.0,
            time_text,
            time_x,
            y + TIME_BASELINE,
            faded.text_secondary,
            None,
        );
        time_x
    };
    card_body::draw_title(surface, faded, fonts, title, right_reserved_x, y);
    let subtitle_shown = card_body::draw_subtitle(surface, faded, fonts, title, subtitle, y);
    card_body::draw_body(surface, faded, fonts, body, y, subtitle_shown);
}
