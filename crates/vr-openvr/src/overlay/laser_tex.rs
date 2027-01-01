use domain::Rgba8;

/// Default emissive cyan color used by the legacy laser texture generators.
pub const DEFAULT_LASER_COLOR: Rgba8 = Rgba8::new(100, 210, 255, 255);

/// Computes a bright core RGB by blending `color` 87% toward white while preserving
/// exact `[235, 250, 255]` output for [`DEFAULT_LASER_COLOR`].
#[inline]
const fn bright_core_rgb(color: Rgba8) -> [u8; 3] {
    const fn mix(c: u8) -> u8 {
        (c as u32 * 13 + 255 * 87).div_ceil(100) as u8
    }
    [mix(color.r()), mix(color.g()), mix(color.b())]
}

/// Generates a 2-split non-premultiplied RGBA8 laser beam texture (`width x height`)
/// tinted to `color`: upper half (`y < h / 2`) is `[r, g, b, 255]`, and lower half
/// (`y >= h / 2`) is `[r, g, b, 0]` to avoid dark bilinear-filter halos.
#[must_use]
pub fn generate_laser_beam_rgba_colored(width: u32, height: u32, color: Rgba8) -> Vec<u8> {
    let w = width.max(1);
    let h = height.max(1);
    let half = h / 2;
    let [r, g, b, _] = color.0;
    let mut buf = [r, g, b, 0].repeat((w as usize) * (h as usize));
    for y in 0..half {
        for x in 0..w {
            let idx = ((y * w + x) as usize) * 4;
            buf[idx..idx + 4].copy_from_slice(&[r, g, b, 255]);
        }
    }
    buf
}

/// Generates a 2-split RGBA8 laser beam texture (`width x height`) in the default cyan color.
#[must_use]
pub fn generate_laser_beam_rgba(width: u32, height: u32) -> Vec<u8> {
    generate_laser_beam_rgba_colored(width, height, DEFAULT_LASER_COLOR)
}

/// Generates a circular non-premultiplied RGBA8 hit-point dot texture (`size x size`)
/// tinted to `color`, with a brightened center core, opaque ring, feathered edge, and
/// halo-free transparent outer pixels (`[r, g, b, 0]`).
#[must_use]
pub fn generate_laser_dot_rgba_colored(size: u32, color: Rgba8) -> Vec<u8> {
    let s = size.max(1);
    let [r, g, b, _] = color.0;
    let [cr, cg, cb] = bright_core_rgb(color);
    if s == 1 {
        return vec![cr, cg, cb, 255];
    }
    let mut buf = [r, g, b, 0].repeat((s as usize) * (s as usize));
    let center = (s as f32 - 1.0) * 0.5;
    for y in 0..s {
        let dy = y as f32 - center;
        for x in 0..s {
            let dx = x as f32 - center;
            let norm_r = (dx * dx + dy * dy).sqrt() / center;
            let idx = ((y * s + x) as usize) * 4;
            if norm_r <= 0.55 {
                buf[idx..idx + 4].copy_from_slice(&[cr, cg, cb, 255]);
            } else if norm_r <= 0.85 {
                buf[idx..idx + 4].copy_from_slice(&[r, g, b, 255]);
            } else if norm_r < 0.98 {
                let t = ((0.98 - norm_r) / 0.13).clamp(0.0, 1.0);
                buf[idx..idx + 4].copy_from_slice(&[r, g, b, (t * 255.0).round() as u8]);
            }
        }
    }
    buf
}

/// Generates a circular RGBA8 hit-point dot texture (`size x size`) in the default cyan color.
#[must_use]
pub fn generate_laser_dot_rgba(size: u32) -> Vec<u8> {
    generate_laser_dot_rgba_colored(size, DEFAULT_LASER_COLOR)
}

/// Generates a 2-split non-premultiplied BGRA8 laser beam texture (`width x height`) for
/// `DXGI_FORMAT_B8G8R8A8_UNORM`: upper half (`y < h / 2`) is `[b, g, r, 255]`, and lower half
/// (`y >= h / 2`) is `[b, g, r, 0]` to avoid dark bilinear-filter halos.
#[must_use]
pub fn generate_laser_beam_bgra_colored(width: u32, height: u32, color: Rgba8) -> Vec<u8> {
    let w = width.max(1);
    let h = height.max(1);
    let half = h / 2;
    let [r, g, b, _] = color.0;
    let mut buf = [b, g, r, 0].repeat((w as usize) * (h as usize));
    for y in 0..half {
        for x in 0..w {
            let idx = ((y * w + x) as usize) * 4;
            buf[idx..idx + 4].copy_from_slice(&[b, g, r, 255]);
        }
    }
    buf
}

/// Generates a circular non-premultiplied BGRA8 hit-point dot texture (`size x size`) for
/// `DXGI_FORMAT_B8G8R8A8_UNORM`, with a brightened center core, opaque ring, feathered edge,
/// and halo-free transparent outer pixels (`[b, g, r, 0]`).
#[must_use]
pub fn generate_laser_dot_bgra_colored(size: u32, color: Rgba8) -> Vec<u8> {
    let s = size.max(1);
    let [r, g, b, _] = color.0;
    let [cr, cg, cb] = bright_core_rgb(color);
    if s == 1 {
        return vec![cb, cg, cr, 255];
    }
    let mut buf = [b, g, r, 0].repeat((s as usize) * (s as usize));
    let center = (s as f32 - 1.0) * 0.5;
    for y in 0..s {
        let dy = y as f32 - center;
        for x in 0..s {
            let dx = x as f32 - center;
            let norm_r = (dx * dx + dy * dy).sqrt() / center;
            let idx = ((y * s + x) as usize) * 4;
            if norm_r <= 0.55 {
                buf[idx..idx + 4].copy_from_slice(&[cb, cg, cr, 255]);
            } else if norm_r <= 0.85 {
                buf[idx..idx + 4].copy_from_slice(&[b, g, r, 255]);
            } else if norm_r < 0.98 {
                let t = ((0.98 - norm_r) / 0.13).clamp(0.0, 1.0);
                buf[idx..idx + 4].copy_from_slice(&[b, g, r, (t * 255.0).round() as u8]);
            }
        }
    }
    buf
}
