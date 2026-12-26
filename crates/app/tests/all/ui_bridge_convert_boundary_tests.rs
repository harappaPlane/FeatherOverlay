use app::rgba_pm_to_bgra_region;
use ui_renderer::DirtyRect;

const SRC_W: u32 = 6;
const SRC_H: u32 = 4;
const SRC_BYTES: usize = (SRC_W * SRC_H * 4) as usize;

fn distinct_rgba_pm() -> Vec<u8> {
    let mut pixels = Vec::with_capacity(SRC_BYTES);
    for idx in 0..(SRC_W * SRC_H) {
        let r = (idx % 16) as u8;
        let g = ((idx * 2) % 32) as u8;
        let b = ((idx * 3) % 48) as u8;
        let a = (128 + idx) as u8;
        assert!(r <= a && g <= a && b <= a);
        pixels.extend_from_slice(&[r, g, b, a]);
    }
    pixels
}

#[test]
fn exact_fit_scratch_swizzles_every_subregion_pixel() {
    let src = distinct_rgba_pm();
    let dirty = DirtyRect::new(1, 1, 3, 2);
    let required = (dirty.width * dirty.height * 4) as usize;
    assert_eq!(required, 24);
    let mut scratch = vec![0u8; required];

    let result = rgba_pm_to_bgra_region(&src, SRC_W, SRC_H, dirty, &mut scratch);
    assert_eq!(result, Some((1, 1, 3, 2, 12)));

    let mut verified = 0u32;
    for y in dirty.y..dirty.y + dirty.height {
        for x in dirty.x..dirty.x + dirty.width {
            let si = ((y * SRC_W + x) * 4) as usize;
            let di = (((y - dirty.y) * dirty.width + (x - dirty.x)) * 4) as usize;
            assert_eq!(
                &scratch[di..di + 4],
                &[src[si + 2], src[si + 1], src[si], src[si + 3]],
                "pixel ({x},{y}) swizzle mismatch"
            );
            verified += 1;
        }
    }
    assert_eq!(verified, 6);
}

#[test]
fn oversized_source_with_enough_scratch_succeeds() {
    let mut src = distinct_rgba_pm();
    src.extend_from_slice(&[0xAA; 8]);
    assert_eq!(src.len(), SRC_BYTES + 8);
    let full = DirtyRect::new(0, 0, SRC_W, SRC_H);
    let mut scratch = vec![0u8; (SRC_W * SRC_H * 4) as usize];

    assert_eq!(
        rgba_pm_to_bgra_region(&src, SRC_W, SRC_H, full, &mut scratch),
        Some((0, 0, 6, 4, 24))
    );
}

#[test]
fn undersized_source_fails_even_with_oversized_scratch() {
    let src = vec![0u8; SRC_BYTES - 1];
    assert_eq!(src.len(), 95);
    let full = DirtyRect::new(0, 0, SRC_W, SRC_H);
    let mut scratch = vec![0u8; 128];

    assert_eq!(
        rgba_pm_to_bgra_region(&src, SRC_W, SRC_H, full, &mut scratch),
        None
    );
}

#[test]
fn zero_dimensions_fail_against_non_empty_dirty_rect() {
    let src = distinct_rgba_pm();
    let dirty = DirtyRect::new(0, 0, 1, 1);
    let mut scratch = vec![0u8; 64];

    assert_eq!(
        rgba_pm_to_bgra_region(&src, 0, SRC_H, dirty, &mut scratch),
        None
    );
    assert_eq!(
        rgba_pm_to_bgra_region(&src, SRC_W, 0, dirty, &mut scratch),
        None
    );
}
