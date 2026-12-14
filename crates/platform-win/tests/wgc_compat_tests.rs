use platform_win::{capture_interval_ns, is_frame_throttled, is_surface_compatible};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_FORMAT, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_R8G8B8A8_UNORM,
    DXGI_FORMAT_R16G16B16A16_FLOAT, DXGI_FORMAT_UNKNOWN,
};

#[test]
fn surface_compatible_only_when_size_and_bgra8_match() {
    let bgra = DXGI_FORMAT_B8G8R8A8_UNORM;
    assert!(is_surface_compatible(1920, 1080, bgra, 1920, 1080));
    assert!(is_surface_compatible(1, 1, bgra, 1, 1));

    // Width / height mismatches (e.g. stale pool surface after resize).
    assert!(!is_surface_compatible(1921, 1080, bgra, 1920, 1080));
    assert!(!is_surface_compatible(1920, 1081, bgra, 1920, 1080));
    assert!(!is_surface_compatible(2560, 1440, bgra, 1920, 1080));
    // Swapped dimensions are not "the same size".
    assert!(!is_surface_compatible(1080, 1920, bgra, 1920, 1080));
    // Zero-size source never matches a real slot.
    assert!(!is_surface_compatible(0, 0, bgra, 1920, 1080));
}

#[test]
fn surface_incompatible_for_other_formats_even_with_same_size() {
    for fmt in [
        DXGI_FORMAT_R8G8B8A8_UNORM,
        DXGI_FORMAT_R16G16B16A16_FLOAT,
        DXGI_FORMAT_UNKNOWN,
        DXGI_FORMAT(0x7fff),
    ] {
        assert!(
            !is_surface_compatible(1920, 1080, fmt, 1920, 1080),
            "format {fmt:?} must be rejected"
        );
    }
}

#[test]
fn frame_throttle_boundaries() {
    let fps = 30;
    let interval = capture_interval_ns(fps);
    let t0 = 10_000_000_000_u64;

    // Never throttled before the first successful copy.
    assert!(!is_frame_throttled(None, 0, fps));
    assert!(!is_frame_throttled(None, t0, fps));

    assert!(is_frame_throttled(Some(t0), t0, fps));
    assert!(is_frame_throttled(Some(t0), t0 + interval - 1, fps));
    assert!(!is_frame_throttled(Some(t0), t0 + interval, fps));
    assert!(!is_frame_throttled(Some(t0), t0 + interval + 1, fps));
    // Non-monotonic clock saturates to 0 elapsed -> still throttled.
    assert!(is_frame_throttled(Some(t0), t0 - 1, fps));
    // 0 fps clamps to 1 fps.
    assert!(is_frame_throttled(Some(t0), t0 + 999_999_999, 0));
    assert!(!is_frame_throttled(Some(t0), t0 + 1_000_000_000, 0));
}

/// Mirrors the `FrameArrived` decision logic: throttle -> compat check -> copy.
/// `last_copy` must only be updated after a successful copy.
fn on_frame(
    last_copy: &mut Option<u64>,
    now: u64,
    src: (u32, u32, DXGI_FORMAT),
    dst: (u32, u32),
) -> bool {
    if is_frame_throttled(*last_copy, now, 30) {
        return false;
    }
    if !is_surface_compatible(src.0, src.1, src.2, dst.0, dst.1) {
        return false; // discarded: must NOT touch last_copy
    }
    *last_copy = Some(now);
    true
}

#[test]
fn resize_discarded_frame_does_not_pollute_throttle_window() {
    let interval = capture_interval_ns(30);
    let bgra = DXGI_FORMAT_B8G8R8A8_UNORM;
    let mut last_copy = None;

    // Steady state at 1920x1080.
    let t0 = 1_000_000_000_u64;
    assert!(on_frame(
        &mut last_copy,
        t0,
        (1920, 1080, bgra),
        (1920, 1080)
    ));
    assert_eq!(last_copy, Some(t0));

    // Resize: slot is already 2560x1440, but first frame is a stale 1920x1080 surface.
    let t1 = t0 + interval; // throttle window elapsed
    assert!(!on_frame(
        &mut last_copy,
        t1,
        (1920, 1080, bgra),
        (2560, 1440)
    ));
    assert_eq!(
        last_copy,
        Some(t0),
        "discarded frame must not update last_copy"
    );

    // Immediately following correctly-sized frame passes with no throttle wait.
    let t2 = t1 + 1_000;
    assert!(!is_frame_throttled(last_copy, t2, 30));
    assert!(on_frame(
        &mut last_copy,
        t2,
        (2560, 1440, bgra),
        (2560, 1440)
    ));
    assert_eq!(last_copy, Some(t2));

    // Repeated discards in a row also never poison the window.
    let mut lc = Some(t0);
    for i in 1..=5 {
        let now = t0 + interval + i;
        assert!(!on_frame(&mut lc, now, (800, 600, bgra), (2560, 1440)));
        assert_eq!(lc, Some(t0));
    }
    assert!(on_frame(
        &mut lc,
        t0 + interval + 6,
        (2560, 1440, bgra),
        (2560, 1440)
    ));

    // A wrong-format discard behaves identically.
    let mut lc = None;
    assert!(!on_frame(
        &mut lc,
        5,
        (64, 64, DXGI_FORMAT_R8G8B8A8_UNORM),
        (64, 64)
    ));
    assert_eq!(lc, None);
    assert!(on_frame(&mut lc, 6, (64, 64, bgra), (64, 64)));
}
