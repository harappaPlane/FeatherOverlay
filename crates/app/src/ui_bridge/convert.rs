use ui_renderer::DirtyRect;

/// Computes the starting byte offset of `(x, y)` in a packed BGRA8 buffer of width `tex_width`.
#[must_use]
pub const fn subregion_byte_offset(x: u32, y: u32, tex_width: u32) -> usize {
    ((y as usize) * (tex_width as usize) + (x as usize)) * 4
}

/// Computes the byte row stride for a packed BGRA8 buffer of width `tex_width`.
#[must_use]
pub const fn subregion_row_pitch(tex_width: u32) -> u32 {
    tex_width * 4
}

/// Converts a clamped premultiplied RGBA8 sub-region to tightly packed BGRA8.
///
/// Returns `(x, y, width, height, row_pitch)` of the uploaded sub-region on success.
pub fn rgba_pm_to_bgra_region(
    src_rgba: &[u8],
    width: u32,
    height: u32,
    dirty: DirtyRect,
    scratch_bgra: &mut [u8],
) -> Option<(u32, u32, u32, u32, u32)> {
    if width == 0 || height == 0 {
        return None;
    }
    let clamped = dirty.clamp_to(width, height);
    if clamped.is_empty() {
        return None;
    }
    let src_required = (width as usize)
        .checked_mul(height as usize)?
        .checked_mul(4)?;
    if src_rgba.len() < src_required {
        return None;
    }
    let region_bytes = (clamped.width as usize)
        .checked_mul(clamped.height as usize)?
        .checked_mul(4)?;
    if scratch_bgra.len() < region_bytes {
        return None;
    }
    let src_stride = width as usize * 4;
    let row_bytes = clamped.width as usize * 4;
    for row in 0..clamped.height {
        let src_start = (clamped.y as usize + row as usize) * src_stride + clamped.x as usize * 4;
        let dst_start = row as usize * row_bytes;
        let src_row = &src_rgba[src_start..src_start + row_bytes];
        let dst_row = &mut scratch_bgra[dst_start..dst_start + row_bytes];
        let (dst_pixels, _) = dst_row.as_chunks_mut::<4>();
        let (src_pixels, _) = src_row.as_chunks::<4>();
        for (dst_px, src_px) in dst_pixels.iter_mut().zip(src_pixels.iter()) {
            dst_px[0] = src_px[2];
            dst_px[1] = src_px[1];
            dst_px[2] = src_px[0];
            dst_px[3] = src_px[3];
        }
    }
    let pitch = clamped.width.checked_mul(4)?;
    Some((clamped.x, clamped.y, clamped.width, clamped.height, pitch))
}
