use crate::common;

use common::satellite_support::uv_px;
use domain::wrist::{hit_test_wrist_media, hit_test_wrist_toast, is_wrist_toast_opaque_uv};
use domain::{WristMediaHit, WristToastHit};
use glam::Vec2;

#[test]
fn hit_test_wrist_media_buttons_seek_clamp_and_guards() {
    let uv = |x: f32, y: f32| uv_px(x, y, 512.0, 116.0);
    assert_eq!(
        hit_test_wrist_media(uv(347.0, 44.0), true),
        Some(WristMediaHit::Prev)
    );
    assert_eq!(
        hit_test_wrist_media(uv(409.0, 44.0), true),
        Some(WristMediaHit::PlayPause)
    );
    assert_eq!(
        hit_test_wrist_media(uv(471.0, 44.0), true),
        Some(WristMediaHit::Next)
    );
    assert_eq!(
        hit_test_wrist_media(uv(409.0, 44.0), false),
        Some(WristMediaHit::PlayPause)
    );

    let center = hit_test_wrist_media(uv(256.0, 98.0), true);
    assert!(matches!(center, Some(WristMediaHit::SeekBar(r)) if (r - 0.5).abs() < 0.05));
    assert_eq!(hit_test_wrist_media(uv(256.0, 98.0), false), None);
    for (x, expect_low) in [(24.0_f32, true), (488.0, false)] {
        match hit_test_wrist_media(uv(x, 98.0), true) {
            Some(WristMediaHit::SeekBar(r)) => {
                assert!(r.is_finite() && (0.0..=1.0).contains(&r));
                if expect_low {
                    assert!(r < 0.1, "x={x} ratio={r}");
                } else {
                    assert!(r > 0.9, "x={x} ratio={r}");
                }
            }
            other => panic!("expected SeekBar at x={x}, got {other:?}"),
        }
    }
    assert_eq!(hit_test_wrist_media(uv(10.0, 98.0), true), None);
    assert_eq!(hit_test_wrist_media(uv(256.0, 79.0), true), None);
    for bad in [
        Vec2::new(f32::NAN, 0.5),
        Vec2::new(0.5, f32::INFINITY),
        Vec2::new(-0.01, 0.5),
        Vec2::new(1.01, 0.5),
    ] {
        assert_eq!(hit_test_wrist_media(bad, true), None, "uv={bad:?}");
    }
}

#[test]
fn hit_test_wrist_toast_clear_dismiss_card_and_opaque_uv() {
    let uv = |x: f32, y: f32| uv_px(x, y, 424.0, 468.0);
    let clear = uv(400.0, 22.0);
    assert_eq!(hit_test_wrist_toast(clear, 0), None);
    assert_eq!(
        hit_test_wrist_toast(clear, 1),
        Some(WristToastHit::ClearAll)
    );

    for (slot, y) in [(0_usize, 120.0_f32), (1, 262.0), (2, 404.0)] {
        let card = uv(212.0, y);
        assert_eq!(
            hit_test_wrist_toast(card, 3),
            Some(WristToastHit::Card(slot))
        );
        let card_top = 56.0 + slot as f32 * 142.0;
        let dismiss = uv(394.0, card_top + 22.0);
        assert_eq!(
            hit_test_wrist_toast(dismiss, 3),
            Some(WristToastHit::DismissSlot(slot))
        );
    }
    assert_eq!(hit_test_wrist_toast(uv(212.0, 120.0), 0), None);

    assert!(!is_wrist_toast_opaque_uv(uv(212.0, 50.0), 3));
    assert!(!is_wrist_toast_opaque_uv(uv(212.0, 191.0), 3));
    assert!(!is_wrist_toast_opaque_uv(uv(212.0, 333.0), 3));
    assert!(!is_wrist_toast_opaque_uv(clear, 0));
    assert!(!is_wrist_toast_opaque_uv(uv(212.0, 120.0), 0));
    assert!(is_wrist_toast_opaque_uv(uv(212.0, 120.0), 3));
    assert!(is_wrist_toast_opaque_uv(clear, 1));
    for bad in [
        Vec2::new(f32::NAN, 0.5),
        Vec2::new(0.5, f32::NEG_INFINITY),
        Vec2::new(-0.01, 0.5),
        Vec2::new(0.5, 1.01),
    ] {
        assert!(!is_wrist_toast_opaque_uv(bad, 3));
    }
}
