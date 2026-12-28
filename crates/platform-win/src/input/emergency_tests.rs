use std::sync::atomic::Ordering;

use super::*;

#[test]
fn decode_key_rejects_zero_and_missing_present_bit() {
    assert_eq!(decode_key(0), None);
    assert_eq!(decode_key(0x1E), None);
    assert_eq!(decode_key(KEY_EXTENDED_BIT | 0x48), None);
}

#[test]
fn encode_decode_round_trip_preserves_scancode_and_extended_flag() {
    for scancode in [0x1E, 0x01, 0x00, 0xFFFF] {
        assert_eq!(
            decode_key(encode_key(scancode, false)),
            Some((scancode, false)),
            "non-extended scancode {scancode:#06x}"
        );
    }
    for scancode in [0x48, 0x1D, 0x00, 0xFFFF] {
        assert_eq!(
            decode_key(encode_key(scancode, true)),
            Some((scancode, true)),
            "extended scancode {scancode:#06x}"
        );
    }
}

#[test]
fn emergency_release_checked_reports_empty_state() {
    EMERGENCY_MOUSE_MASK.store(0, Ordering::SeqCst);
    for slot in &EMERGENCY_KEYS {
        slot.store(0, Ordering::SeqCst);
    }
    assert_eq!(
        emergency_release_all_inputs_checked(),
        EmergencyReleaseReport {
            released: 0,
            total: 0,
            dropped: 0,
            error: None,
        }
    );
}
