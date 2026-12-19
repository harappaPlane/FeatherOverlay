use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT, DXGI_FORMAT_B8G8R8A8_UNORM};

use crate::capture::triple_buffer::capture_interval_ns;

/// Returns `true` while `now_ns` is still inside the `1 / fps` throttle window
/// that started at `last_copy_ns`. Never throttles before the first copy.
#[must_use]
pub fn is_frame_throttled(last_copy_ns: Option<u64>, now_ns: u64, fps: u32) -> bool {
    last_copy_ns.is_some_and(|prev| now_ns.saturating_sub(prev) < capture_interval_ns(fps))
}

/// Returns `true` when the incoming frame should be skipped (either paused or throttled).
#[must_use]
pub fn should_skip_frame(paused: bool, last_copy_ns: Option<u64>, now_ns: u64, fps: u32) -> bool {
    paused || is_frame_throttled(last_copy_ns, now_ns, fps)
}

/// Returns `true` if a WGC source surface can be copied into a destination slot:
/// the source must be at least as large as the non-zero destination and use
/// `DXGI_FORMAT_B8G8R8A8_UNORM` (padded WGC surfaces are copied via a sub-box).
#[must_use]
pub fn is_surface_compatible(
    src_width: u32,
    src_height: u32,
    src_format: DXGI_FORMAT,
    dst_width: u32,
    dst_height: u32,
) -> bool {
    dst_width > 0
        && dst_height > 0
        && src_width >= dst_width
        && src_height >= dst_height
        && src_format == DXGI_FORMAT_B8G8R8A8_UNORM
}

/// Returns `true` when a source surface larger than the destination requires a
/// `CopySubresourceRegion` sub-box copy instead of a full `CopyResource`.
#[must_use]
pub const fn needs_subresource_copy(
    src_width: u32,
    src_height: u32,
    dst_width: u32,
    dst_height: u32,
) -> bool {
    src_width >= dst_width
        && src_height >= dst_height
        && (src_width > dst_width || src_height > dst_height)
}
