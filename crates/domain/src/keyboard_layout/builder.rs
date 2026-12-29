use super::{KEYBOARD_HEADER_HEIGHT_PX, KeyDef, KeyKind};
use crate::ui_tokens::KEY_GAP_PX;

const OUTER_PAD_PX: f32 = 12.0;
const CLOSE_KEY_WIDTH_PX: f32 = 36.0;
const CLOSE_KEY_HEIGHT_PX: f32 = 28.0;

/// Shared compile-time UV builder for preset key tables.
#[allow(clippy::too_many_arguments)]
pub(super) const fn make_key(
    id: u8,
    label: &'static str,
    shift_label: &'static str,
    row_start: u8,
    row_end: u8,
    num_rows: u8,
    x0: f32,
    x1: f32,
    total_x: f32,
    tex_w: f32,
    tex_h: f32,
    scancode: u16,
    extended: bool,
    kind: KeyKind,
) -> KeyDef {
    let half_gap = KEY_GAP_PX * 0.5;
    let key_top = OUTER_PAD_PX + KEYBOARD_HEADER_HEIGHT_PX;
    let inner_w = tex_w - OUTER_PAD_PX * 2.0;
    let inner_h = tex_h - key_top - OUTER_PAD_PX;
    let px_x0 = OUTER_PAD_PX + (x0 / total_x) * inner_w + half_gap;
    let px_x1 = OUTER_PAD_PX + (x1 / total_x) * inner_w - half_gap;
    let px_y0 = key_top + (row_start as f32 / num_rows as f32) * inner_h + half_gap;
    let px_y1 = key_top + ((row_end + 1) as f32 / num_rows as f32) * inner_h - half_gap;
    KeyDef {
        id,
        label,
        shift_label,
        u_min: px_x0 / tex_w,
        v_min: px_y0 / tex_h,
        u_max: px_x1 / tex_w,
        v_max: px_y1 / tex_h,
        scancode,
        extended,
        kind,
    }
}

/// Builds the header close button aligned to the top-right panel corner.
pub(super) const fn make_close_key(id: u8, tex_w: f32, tex_h: f32) -> KeyDef {
    let px_x1 = tex_w - OUTER_PAD_PX;
    let px_x0 = px_x1 - CLOSE_KEY_WIDTH_PX;
    let center_y = OUTER_PAD_PX + KEYBOARD_HEADER_HEIGHT_PX * 0.5;
    let half_h = CLOSE_KEY_HEIGHT_PX * 0.5;
    let px_y0 = center_y - half_h;
    let px_y1 = center_y + half_h;
    KeyDef {
        id,
        label: "×",
        shift_label: "×",
        u_min: px_x0 / tex_w,
        v_min: px_y0 / tex_h,
        u_max: px_x1 / tex_w,
        v_max: px_y1 / tex_h,
        scancode: 0,
        extended: false,
        kind: KeyKind::CloseKeyboard,
    }
}
