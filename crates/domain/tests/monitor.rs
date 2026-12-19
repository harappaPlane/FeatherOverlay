use domain::{MAX_MONITORS, MonitorLayout, MonitorRect};
use glam::Vec2;

#[test]
fn monitor_single_negative_origins_mixed_dpi_and_clamping() {
    let single = MonitorLayout::from_monitors(&[MonitorRect {
        left: 0,
        top: 0,
        width: 1920,
        height: 1080,
        is_primary: true,
    }]);
    assert_eq!(single.uv_to_sendinput_abs(0, Vec2::ZERO), Some((0, 0)));
    assert_eq!(
        single.uv_to_sendinput_abs(0, Vec2::ONE),
        Some((65535, 65535))
    );
    assert_eq!(
        single.uv_to_sendinput_abs(0, Vec2::new(-0.5, 1.5)),
        Some((0, 65535))
    );
    assert_eq!(single.uv_to_sendinput_abs(1, Vec2::ZERO), None);
    assert_eq!(
        single.uv_to_sendinput_abs(0, Vec2::new(f32::NAN, 0.5)),
        None
    );

    // Left sub-monitor (-1920, 0) + Top sub-monitor (0, -1080) + Primary 4K (0, 0, 3840x2160)
    let multi = MonitorLayout::from_monitors(&[
        MonitorRect {
            left: -1920,
            top: 0,
            width: 1920,
            height: 1080,
            is_primary: false,
        },
        MonitorRect {
            left: 0,
            top: -1080,
            width: 1920,
            height: 1080,
            is_primary: false,
        },
        MonitorRect {
            left: 0,
            top: 0,
            width: 3840,
            height: 2160,
            is_primary: true,
        },
    ]);
    assert_eq!(multi.primary_index(), 2);
    assert_eq!(multi.virtual_x, -1920);
    assert_eq!(multi.virtual_y, -1080);
    assert_eq!(multi.virtual_width, 5760);
    assert_eq!(multi.virtual_height, 3240);
    assert_eq!(multi.uv_to_virtual_px(0, Vec2::ZERO), Some((-1920, 0)));
    assert_eq!(multi.uv_to_virtual_px(1, Vec2::ZERO), Some((0, -1080)));
    assert_eq!(multi.uv_to_virtual_px(2, Vec2::ONE), Some((3839, 2159)));
    assert_eq!(multi.uv_to_sendinput_abs(0, Vec2::ZERO), Some((0, 21852)));
    assert_eq!(
        multi.uv_to_sendinput_abs(2, Vec2::ONE),
        Some((65535, 65535))
    );
}

#[test]
fn monitor_degenerate_0px_1px_empty_and_truncation() {
    let degen = MonitorLayout::from_monitors(&[
        MonitorRect {
            left: 0,
            top: 0,
            width: 0,
            height: 100,
            is_primary: false,
        },
        MonitorRect {
            left: 0,
            top: 0,
            width: 1,
            height: 1,
            is_primary: false,
        },
    ]);
    assert_eq!(degen.monitors.len(), 1);
    assert_eq!(degen.primary_index(), 0);
    assert_eq!(degen.uv_to_sendinput_abs(0, Vec2::ZERO), Some((0, 0)));
    assert_eq!(degen.uv_to_virtual_px(0, Vec2::ZERO), Some((0, 0)));
    assert_eq!(degen.uv_to_sendinput_abs(1, Vec2::ZERO), None);

    let all_degen = MonitorLayout::from_monitors(&[MonitorRect {
        left: 0,
        top: 0,
        width: 0,
        height: 100,
        is_primary: false,
    }]);
    assert!(all_degen.monitors.is_empty());
    assert_eq!(all_degen.uv_to_sendinput_abs(0, Vec2::ZERO), None);
    assert_eq!(all_degen.uv_to_virtual_px(0, Vec2::ZERO), None);

    let one_px = MonitorLayout::from_monitors(&[MonitorRect {
        left: 10,
        top: 20,
        width: 1,
        height: 1,
        is_primary: true,
    }]);
    assert_eq!(
        one_px.uv_to_virtual_px(0, Vec2::new(0.5, 0.5)),
        Some((10, 20))
    );
    assert_eq!(
        one_px.uv_to_sendinput_abs(0, Vec2::new(0.5, 0.5)),
        Some((0, 0))
    );

    assert_eq!(
        MonitorLayout::default().uv_to_sendinput_abs(0, Vec2::ZERO),
        None
    );

    let many = [MonitorRect {
        left: 0,
        top: 0,
        width: 100,
        height: 100,
        is_primary: false,
    }; MAX_MONITORS + 3];
    assert_eq!(
        MonitorLayout::from_monitors(&many).monitors.len(),
        MAX_MONITORS
    );
}
