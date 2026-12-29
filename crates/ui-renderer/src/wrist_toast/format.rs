use core::fmt::Write;

use domain::{DeviceRole, Language};

use crate::wrist::text::StackStr;

use super::ToastCardContent;

/// Formats elapsed time as a compact relative label (`now`, `1m ago`, `2h ago`).
pub(super) fn format_relative_time(
    elapsed_ms: u64,
    lang: Language,
    buf: &mut StackStr<24>,
) -> &str {
    let s = crate::i18n::strings(lang);
    if elapsed_ms < 60_000 {
        buf.push_str(&s.time_now);
    } else if elapsed_ms < 3_600_000 {
        let mins = elapsed_ms / 60_000;
        let _ = write!(buf, "{mins}{}", s.time_min_suffix);
    } else {
        let hours = (elapsed_ms / 3_600_000).min(99);
        let _ = write!(buf, "{hours}{}", s.time_hour_suffix);
    }
    buf.as_str()
}

/// Formats the body line for a low-battery card (device label plus percentage).
pub(super) fn format_low_battery_body(
    role: DeviceRole,
    percent: u8,
    lang: Language,
    buf: &mut StackStr<64>,
) -> &str {
    let s = crate::i18n::strings(lang);
    match role {
        DeviceRole::Hmd => buf.push_str(&s.device_hmd),
        DeviceRole::LeftController => buf.push_str(&s.device_left_hand),
        DeviceRole::RightController => buf.push_str(&s.device_right_hand),
        DeviceRole::Tracker(n) => {
            let _ = write!(buf, "T{}", u16::from(n) + 1);
        }
    }
    let _ = write!(buf, " {percent}%");
    buf.as_str()
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    for &byte in bytes {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
}

fn hash_len_prefixed(hash: &mut u64, bytes: &[u8]) {
    let len = bytes.len() as u64;
    fnv1a_update(hash, &len.to_le_bytes());
    fnv1a_update(hash, bytes);
}

/// 64-bit FNV-1a fingerprint of a Windows card's text and icon payload.
pub(super) fn fingerprint_card(card: Option<ToastCardContent<'_>>) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    match card {
        None => fnv1a_update(&mut hash, &[0]),
        Some(card) => {
            fnv1a_update(&mut hash, &[1]);
            hash_len_prefixed(&mut hash, card.title.as_bytes());
            hash_len_prefixed(&mut hash, card.subtitle.as_bytes());
            hash_len_prefixed(&mut hash, card.body.as_bytes());
            match card.icon_rgba_pm {
                Some(bytes) => {
                    fnv1a_update(&mut hash, &[1]);
                    hash_len_prefixed(&mut hash, bytes);
                }
                None => fnv1a_update(&mut hash, &[0]),
            }
        }
    }
    hash
}
