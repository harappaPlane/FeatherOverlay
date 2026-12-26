use glam::Vec2;

use crate::types::{WristMediaHit, WristToastHit};

use super::satellites::{
    WRIST_MEDIA_TEX_HEIGHT, WRIST_MEDIA_TEX_WIDTH, WRIST_TOAST_TEX_HEIGHT, WRIST_TOAST_TEX_WIDTH,
};

fn valid_uv(uv: Vec2) -> bool {
    uv.x.is_finite()
        && uv.y.is_finite()
        && (0.0..=1.0).contains(&uv.x)
        && (0.0..=1.0).contains(&uv.y)
}

#[must_use]
pub fn hit_test_wrist_media(uv: Vec2, can_seek: bool) -> Option<WristMediaHit> {
    if !valid_uv(uv) {
        return None;
    }
    let px = uv.x * WRIST_MEDIA_TEX_WIDTH as f32;
    let py = uv.y * WRIST_MEDIA_TEX_HEIGHT as f32;
    if (15.0..=73.0).contains(&py) {
        if (318.0..=376.0).contains(&px) {
            return Some(WristMediaHit::Prev);
        }
        if (380.0..=438.0).contains(&px) {
            return Some(WristMediaHit::PlayPause);
        }
        if (442.0..=500.0).contains(&px) {
            return Some(WristMediaHit::Next);
        }
    }
    if can_seek && (20.0..=492.0).contains(&px) && (82.0..=114.0).contains(&py) {
        let ratio = ((px - 22.0) / 468.0).clamp(0.0, 1.0);
        return Some(WristMediaHit::SeekBar(ratio));
    }
    None
}

#[must_use]
pub fn hit_test_wrist_toast(uv: Vec2, visible_count: usize) -> Option<WristToastHit> {
    if visible_count == 0 || !valid_uv(uv) {
        return None;
    }
    let px = uv.x * WRIST_TOAST_TEX_WIDTH as f32;
    let py = uv.y * WRIST_TOAST_TEX_HEIGHT as f32;
    if (274.0..=418.0).contains(&px) && (0.0..=44.0).contains(&py) {
        return Some(WristToastHit::ClearAll);
    }
    for slot in 0..visible_count.min(3) {
        let card_y = 56.0 + slot as f32 * 142.0;
        if (0.0..=408.0).contains(&px) && (card_y..=card_y + 128.0).contains(&py) {
            if px >= 364.0 && py < card_y + 44.0 {
                return Some(WristToastHit::DismissSlot(slot));
            }
            return Some(WristToastHit::Card(slot));
        }
    }
    None
}

#[must_use]
pub fn is_wrist_toast_opaque_uv(uv: Vec2, visible_count: usize) -> bool {
    hit_test_wrist_toast(uv, visible_count).is_some()
}
