use super::{KeyDef, KeyKind};
use crate::ui_tokens::KEY_GAP_PX;

const OUTER_PAD_PX: f32 = 12.0;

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
    let inner_w = tex_w - OUTER_PAD_PX * 2.0;
    let inner_h = tex_h - OUTER_PAD_PX * 2.0;
    let px_x0 = OUTER_PAD_PX + (x0 / total_x) * inner_w + half_gap;
    let px_x1 = OUTER_PAD_PX + (x1 / total_x) * inner_w - half_gap;
    let px_y0 = OUTER_PAD_PX + (row_start as f32 / num_rows as f32) * inner_h + half_gap;
    let px_y1 = OUTER_PAD_PX + ((row_end + 1) as f32 / num_rows as f32) * inner_h - half_gap;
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
