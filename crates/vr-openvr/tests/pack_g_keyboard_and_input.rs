use domain::{KeyVisualState, KeyboardLayout, KeyboardLayoutKind};
use glam::{Affine3A, Mat3, Vec3};
use vr_openvr::{
    DirtyRect, KEYBOARD_TEX_WIDTH, KeyboardRenderer, resolve_hmd_pose, sanitize_battery_sample,
};

fn pixel_alpha(bytes: &[u8], x: u32, y: u32) -> u8 {
    let idx = ((y as usize) * KEYBOARD_TEX_WIDTH as usize + x as usize) * 4;
    bytes[idx + 3]
}

fn changed_pixels_in_rect(before: &[u8], after: &[u8], rect: DirtyRect) -> usize {
    let mut changed = 0usize;
    for y in rect.y..rect.y + rect.height {
        for x in rect.x..rect.x + rect.width {
            let idx = ((y as usize) * KEYBOARD_TEX_WIDTH as usize + x as usize) * 4;
            if before[idx..idx + 4] != after[idx..idx + 4] {
                changed += 1;
            }
        }
    }
    changed
}

#[test]
fn keyboard_repeated_hover_does_not_accumulate_padding_alpha() {
    let mut renderer = KeyboardRenderer::new(KeyboardLayoutKind::Us);
    let layout = KeyboardLayout::for_kind(KeyboardLayoutKind::Us);
    let key = &layout.keys()[0];
    let rect = KeyboardRenderer::key_pixel_rect(key);
    assert!(rect.width > 0 && rect.height > 0);

    let pristine = renderer.bgra_bytes().to_vec();
    assert_eq!(
        pixel_alpha(&pristine, rect.x, rect.y),
        245,
        "initial padding alpha must be 245 without SourceOver accumulation"
    );

    // 10 full hover/unhover cycles: every redraw must fire and keep padding alpha stable.
    for cycle in 0..10 {
        let hovered_rect = renderer
            .redraw_key(key.id, KeyVisualState::Hovered)
            .expect("Normal -> Hovered must return DirtyRect");
        assert_eq!(hovered_rect, rect);
        assert_eq!(renderer.key_state(key.id), KeyVisualState::Hovered);
        assert_eq!(
            pixel_alpha(renderer.bgra_bytes(), rect.x, rect.y),
            245,
            "cycle {cycle}: hovered padding alpha must stay 245"
        );
        assert!(
            changed_pixels_in_rect(&pristine, renderer.bgra_bytes(), rect) > 0,
            "cycle {cycle}: Hovered transition must actually repaint the key"
        );

        let normal_rect = renderer
            .redraw_key(key.id, KeyVisualState::Normal)
            .expect("Hovered -> Normal must return DirtyRect");
        assert_eq!(normal_rect, rect);
        assert_eq!(renderer.key_state(key.id), KeyVisualState::Normal);
        assert_eq!(
            pixel_alpha(renderer.bgra_bytes(), rect.x, rect.y),
            245,
            "cycle {cycle}: normal padding alpha must stay 245"
        );
    }

    // Returning to Normal must restore the pristine base frame with no halo residue.
    assert_eq!(renderer.bgra_bytes(), pristine.as_slice());
}

#[test]
fn resolve_hmd_pose_holds_last_valid_pose_on_tracking_loss() {
    let mut last = Affine3A::IDENTITY;
    assert_eq!(
        resolve_hmd_pose(None, &mut last),
        Affine3A::IDENTITY,
        "tracking loss before any valid sample holds the identity baseline"
    );

    let p1 = Affine3A::from_translation(Vec3::new(0.2, 1.65, -0.3));
    assert_eq!(resolve_hmd_pose(Some(p1), &mut last), p1);
    assert_eq!(last, p1);

    // Multi-tick tracking loss: None must hold p1, never snap back to floor origin.
    for tick in 0..5 {
        let held = resolve_hmd_pose(None, &mut last);
        assert_eq!(
            held, p1,
            "tick {tick}: tracking loss must hold last valid pose"
        );
        assert_eq!(
            last, p1,
            "tick {tick}: last valid pose must not be overwritten"
        );
        assert_ne!(held, Affine3A::IDENTITY, "must not snap to floor origin");
    }

    // Non-finite poses (NaN / Inf) must be rejected as invalid samples.
    let non_finite = [
        Affine3A::from_translation(Vec3::NAN),
        Affine3A::from_translation(Vec3::new(f32::INFINITY, 1.6, 0.0)),
        Affine3A::from_mat3_translation(
            Mat3::from_cols(Vec3::X, Vec3::Y, Vec3::new(f32::NAN, 0.0, 1.0)),
            Vec3::ZERO,
        ),
    ];
    for bad in non_finite {
        assert_eq!(resolve_hmd_pose(Some(bad), &mut last), p1);
        assert_eq!(last, p1);
    }

    // Recovery on a later tick: a fresh valid pose is accepted and becomes the new hold.
    let p2 = Affine3A::from_translation(Vec3::new(-0.4, 1.72, -0.15));
    assert_eq!(resolve_hmd_pose(Some(p2), &mut last), p2);
    assert_eq!(last, p2);
    assert_eq!(resolve_hmd_pose(None, &mut last), p2);
}

#[test]
fn sanitize_battery_sample_skips_failed_or_non_finite_reads() {
    assert_eq!(sanitize_battery_sample(true, true, 0.75), Some(0.75));
    assert_eq!(sanitize_battery_sample(true, true, 1.5), Some(1.0));
    assert_eq!(sanitize_battery_sample(true, true, -0.2), Some(0.0));
    assert_eq!(sanitize_battery_sample(true, true, 0.0), Some(0.0));
    assert_eq!(sanitize_battery_sample(true, true, 1.0), Some(1.0));

    // Failed property reads must yield None, never a bogus 0% sample.
    assert_eq!(sanitize_battery_sample(true, false, 0.0), None);
    assert_eq!(sanitize_battery_sample(false, true, 0.8), None);
    assert_eq!(sanitize_battery_sample(false, false, 0.5), None);

    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert_eq!(sanitize_battery_sample(true, true, bad), None);
    }
}
