use vr_openvr::overlay::laser::{generate_laser_beam_rgba, generate_laser_dot_rgba};

const HALO_RGB: [u8; 3] = [100, 210, 255];

#[test]
fn laser_beam_transparent_lower_half_uses_emissive_rgb_with_zero_alpha() {
    let (width, height) = (2_u32, 10_u32);
    let beam = generate_laser_beam_rgba(width, height);
    assert_eq!(beam.len(), (width * height * 4) as usize);

    for y in 0..height {
        for x in 0..width {
            let idx = ((y * width + x) as usize) * 4;
            let px = &beam[idx..idx + 4];
            if y < height / 2 {
                assert_eq!(
                    px,
                    &[HALO_RGB[0], HALO_RGB[1], HALO_RGB[2], 255],
                    "upper pixel ({x},{y}) must stay opaque cyan"
                );
            } else {
                assert_eq!(
                    px,
                    &[HALO_RGB[0], HALO_RGB[1], HALO_RGB[2], 0],
                    "transparent lower pixel ({x},{y}) must avoid black halo"
                );
            }
        }
    }
}

#[test]
fn laser_dot_transparent_pixels_use_emissive_rgb_and_outer_corner_is_clear() {
    let size = 32_u32;
    let dot = generate_laser_dot_rgba(size);
    assert_eq!(dot.len(), (size * size * 4) as usize);

    let pixel = |x: u32, y: u32| {
        let idx = ((y * size + x) as usize) * 4;
        [dot[idx], dot[idx + 1], dot[idx + 2], dot[idx + 3]]
    };

    for (x, y) in [(0, 0), (size - 1, 0), (0, size - 1), (size - 1, size - 1)] {
        assert_eq!(
            pixel(x, y),
            [HALO_RGB[0], HALO_RGB[1], HALO_RGB[2], 0],
            "outer corner ({x},{y}) must be transparent halo-free cyan"
        );
    }

    for y in 0..size {
        for x in 0..size {
            let px = pixel(x, y);
            if px[3] == 0 {
                assert_eq!(
                    px,
                    [HALO_RGB[0], HALO_RGB[1], HALO_RGB[2], 0],
                    "every transparent dot pixel ({x},{y}) must carry emissive RGB"
                );
            }
        }
    }
}
