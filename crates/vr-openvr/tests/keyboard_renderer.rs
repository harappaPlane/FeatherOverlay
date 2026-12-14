use domain::{KeyVisualState, KeyboardLayout, KeyboardLayoutKind};
use vr_openvr::{DirtyRect, KEYBOARD_TEX_HEIGHT, KEYBOARD_TEX_WIDTH, KeyboardRenderer};

fn rect_contains(rect: DirtyRect, x: u32, y: u32) -> bool {
    x >= rect.x && x < rect.x + rect.width && y >= rect.y && y < rect.y + rect.height
}

fn diff_pixels_inside_and_outside(before: &[u8], after: &[u8], rect: DirtyRect) -> (usize, usize) {
    let mut inside_changed = 0_usize;
    let mut outside_changed = 0_usize;
    let w = KEYBOARD_TEX_WIDTH as usize;
    for y in 0..KEYBOARD_TEX_HEIGHT {
        for x in 0..KEYBOARD_TEX_WIDTH {
            let idx = ((y as usize) * w + (x as usize)) * 4;
            if before[idx..idx + 4] != after[idx..idx + 4] {
                if rect_contains(rect, x, y) {
                    inside_changed += 1;
                } else {
                    outside_changed += 1;
                }
            }
        }
    }
    (inside_changed, outside_changed)
}

#[test]
fn base_textures_generate_1024x384_bgra8_for_jis_and_us() {
    let jis = KeyboardRenderer::new(KeyboardLayoutKind::Jis);
    let us = KeyboardRenderer::new(KeyboardLayoutKind::Us);

    assert_eq!(jis.dimensions(), (1024, 384));
    assert_eq!(us.dimensions(), (1024, 384));
    assert_eq!(jis.layout_kind(), KeyboardLayoutKind::Jis);
    assert_eq!(us.layout_kind(), KeyboardLayoutKind::Us);

    let expected_len = (KEYBOARD_TEX_WIDTH * KEYBOARD_TEX_HEIGHT * 4) as usize;
    assert_eq!(jis.bgra_bytes().len(), expected_len);
    assert_eq!(us.bgra_bytes().len(), expected_len);

    // Base textures must contain non-zero rendered pixels and differ between JIS and US.
    assert!(jis.bgra_bytes().iter().any(|&b| b != 0));
    assert_ne!(jis.bgra_bytes(), us.bgra_bytes());
}

#[test]
fn set_layout_returns_full_dirty_rect_and_resets_states() {
    let mut renderer = KeyboardRenderer::new(KeyboardLayoutKind::Jis);
    let first_key_id = KeyboardLayout::for_kind(KeyboardLayoutKind::Jis).keys()[0].id;
    assert!(
        renderer
            .redraw_key(first_key_id, KeyVisualState::Locked)
            .is_some()
    );
    assert_eq!(renderer.key_state(first_key_id), KeyVisualState::Locked);

    let jis_snapshot = renderer.bgra_bytes().to_vec();
    let dirty = renderer.set_layout(KeyboardLayoutKind::Us);
    assert_eq!(
        dirty,
        DirtyRect {
            x: 0,
            y: 0,
            width: 1024,
            height: 384,
        }
    );
    assert_eq!(renderer.layout_kind(), KeyboardLayoutKind::Us);
    assert_eq!(renderer.key_state(first_key_id), KeyVisualState::Normal);
    assert_ne!(renderer.bgra_bytes(), jis_snapshot.as_slice());
}

#[test]
fn key_state_transitions_update_only_dirty_rect_and_emit_bgra_order() {
    let mut renderer = KeyboardRenderer::new(KeyboardLayoutKind::Us);
    let layout = KeyboardLayout::for_kind(KeyboardLayoutKind::Us);
    let key = &layout.keys()[0];
    let expected_rect = KeyboardRenderer::key_pixel_rect(key);

    assert!(expected_rect.width > 0 && expected_rect.height > 0);
    assert!(expected_rect.x + expected_rect.width <= KEYBOARD_TEX_WIDTH);
    assert!(expected_rect.y + expected_rect.height <= KEYBOARD_TEX_HEIGHT);

    // No-op transition to current state or invalid key ID returns None.
    assert_eq!(renderer.redraw_key(key.id, KeyVisualState::Normal), None);
    assert_eq!(renderer.redraw_key(250, KeyVisualState::Hovered), None);

    let states = [
        KeyVisualState::Hovered,
        KeyVisualState::Pressed,
        KeyVisualState::OneShot,
        KeyVisualState::Locked,
        KeyVisualState::Normal,
    ];

    for &next_state in &states {
        let before = renderer.bgra_bytes().to_vec();
        let rect = renderer
            .redraw_key(key.id, next_state)
            .expect("state transition must return DirtyRect");
        assert_eq!(rect, expected_rect);
        assert_eq!(renderer.key_state(key.id), next_state);

        let after = renderer.bgra_bytes();
        let (inside_changed, outside_changed) =
            diff_pixels_inside_and_outside(&before, after, rect);
        assert!(
            inside_changed > 0,
            "transition to {next_state:?} must change pixels inside dirty_rect"
        );
        assert_eq!(
            outside_changed, 0,
            "transition to {next_state:?} must not touch pixels outside dirty_rect"
        );

        // Verify Pressed state renders blue-dominant BGRA pixel at key interior (B > R).
        if next_state == KeyVisualState::Pressed {
            let cx = (rect.x + rect.width / 2) as usize;
            let cy = (rect.y + rect.height / 4) as usize;
            let idx = (cy * KEYBOARD_TEX_WIDTH as usize + cx) * 4;
            let (b, _g, r, a) = (after[idx], after[idx + 1], after[idx + 2], after[idx + 3]);
            assert!(
                b > r,
                "expected BGRA blue > red for Pressed key, got B={b} R={r}"
            );
            assert_eq!(a, 255);
        }
    }
}
