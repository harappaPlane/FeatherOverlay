use domain::wrist::{
    BATTERY_SLIDE_X_M, MEDIA_SLIDE_Y_M, SATELLITE_ANIM_DURATION_SECS, SATELLITE_GAP_PX,
    SatelliteAnim, TOAST_SLIDE_X_M, WRIST_BATTERY_TEX_HEIGHT, WRIST_BATTERY_TEX_WIDTH,
    WRIST_MEDIA_SEEK_DIRTY_RECT, WRIST_MEDIA_TEX_HEIGHT, WRIST_MEDIA_TEX_WIDTH, WRIST_TEX_HEIGHT,
    WRIST_TEX_WIDTH, WRIST_TOAST_TEX_HEIGHT, WRIST_TOAST_TEX_WIDTH, satellite_dimensions_px,
    satellite_local_offset, satellite_width_meters,
};
use domain::{
    INITIAL_COMMAND_CAPACITY, MAX_WRIST_TOASTS, OverlayId, WRIST_BATTERY_VISIBLE_ROWS,
    WRIST_TOAST_VISIBLE_SLOTS,
};
use glam::Vec3;

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-6
}

#[test]
fn satellite_anim_ease_closing_suppression_guards_and_reset() {
    let mut anim = SatelliteAnim {
        progress: 0.0,
        target_open: false,
        overlay_visible: false,
        last_alpha_sent: 0.0,
    };
    assert_eq!(anim.eased(), 0.0);
    assert!(!anim.is_interactive());

    anim.target_open = true;
    let _ = anim.step(SATELLITE_ANIM_DURATION_SECS * 0.5);
    assert!((anim.progress - 0.5).abs() < 1e-4);
    assert!((anim.eased() - 0.875).abs() < 1e-4);
    assert!(anim.overlay_visible && anim.is_interactive());
    assert!((anim.last_alpha_sent - anim.eased()).abs() < 1e-3);

    let _ = anim.step(SATELLITE_ANIM_DURATION_SECS);
    assert!((anim.progress - 1.0).abs() < 1e-5);
    assert!((anim.eased() - 1.0).abs() < 1e-5);
    assert!((anim.last_alpha_sent - 1.0).abs() < 1e-5);

    // Closing immediately suppresses hit-testing while progress is still > 0.
    anim.target_open = false;
    assert!(!anim.is_interactive());
    let before = anim.progress;
    let _ = anim.step(f32::NAN);
    assert_eq!(anim.progress, before);
    let _ = anim.step(-0.05);
    assert_eq!(anim.progress, before);
    let _ = anim.step(SATELLITE_ANIM_DURATION_SECS * 0.5);
    assert!((anim.progress - 0.5).abs() < 1e-4);
    assert!(anim.overlay_visible && !anim.is_interactive());
    let _ = anim.step(SATELLITE_ANIM_DURATION_SECS);
    assert_eq!(anim.progress, 0.0);
    assert!(!anim.overlay_visible && !anim.is_interactive());
    assert!(anim.last_alpha_sent.abs() < 1e-5);

    anim.progress = 0.7;
    anim.target_open = true;
    anim.overlay_visible = true;
    anim.last_alpha_sent = 0.8;
    anim.reset_hidden();
    assert_eq!(anim.progress, 0.0);
    assert_eq!(anim.last_alpha_sent, -1.0);
    assert!(!anim.overlay_visible && !anim.is_interactive());
}

#[test]
fn satellite_constants_dimensions_fixed_offsets_and_slide_amounts() {
    assert_eq!(INITIAL_COMMAND_CAPACITY, 224);
    assert_eq!(MAX_WRIST_TOASTS, 16);
    assert_eq!(WRIST_TOAST_VISIBLE_SLOTS, 3);
    assert_eq!(WRIST_BATTERY_VISIBLE_ROWS, 3);
    assert_eq!((WRIST_TEX_WIDTH, WRIST_TEX_HEIGHT), (512, 424));
    assert_eq!((WRIST_MEDIA_TEX_WIDTH, WRIST_MEDIA_TEX_HEIGHT), (512, 116));
    assert_eq!(
        (WRIST_BATTERY_TEX_WIDTH, WRIST_BATTERY_TEX_HEIGHT),
        (424, 424)
    );
    assert_eq!((WRIST_TOAST_TEX_WIDTH, WRIST_TOAST_TEX_HEIGHT), (424, 468));
    assert_eq!(SATELLITE_GAP_PX, 20.0);
    assert_eq!(SATELLITE_ANIM_DURATION_SECS, 0.15);
    assert_eq!(MEDIA_SLIDE_Y_M, 0.010);
    assert_eq!(BATTERY_SLIDE_X_M, 0.012);
    assert_eq!(TOAST_SLIDE_X_M, 0.010);
    assert_eq!(WRIST_MEDIA_SEEK_DIRTY_RECT, (16, 84, 480, 26));
    assert_eq!(satellite_dimensions_px(OverlayId::Wrist), (512, 424));
    assert_eq!(satellite_dimensions_px(OverlayId::WristMedia), (512, 116));
    assert_eq!(satellite_dimensions_px(OverlayId::WristBattery), (424, 424));
    assert_eq!(satellite_dimensions_px(OverlayId::WristToast), (424, 468));

    let width = 0.12_f32;
    assert!(close(
        satellite_width_meters(OverlayId::WristMedia, width),
        width
    ));
    let small = width * 424.0 / 512.0;
    assert!(close(
        satellite_width_meters(OverlayId::WristBattery, width),
        small
    ));
    assert!(close(
        satellite_width_meters(OverlayId::WristToast, width),
        small
    ));

    let px = width / 512.0;
    let top = 424.0 * 0.5 * px;
    let clock_dock_y = 0.0_f32;
    let media = satellite_local_offset(OverlayId::WristMedia, width, 1.0);
    let battery = satellite_local_offset(OverlayId::WristBattery, width, 1.0);
    let toast = satellite_local_offset(OverlayId::WristToast, width, 1.0);
    assert!(close(media.x, 0.0));
    assert!(close(media.y, top + (20.0 + 116.0 * 0.5) * px));
    assert!(close(battery.x, width * 0.5 + (20.0 + 424.0 * 0.5) * px));
    assert!(close(battery.y, clock_dock_y));
    assert!(close(toast.x, -width * 0.5 - (20.0 + 424.0 * 0.5) * px));
    assert!(close(toast.y, (top - 424.0 * px) + 468.0 * 0.5 * px));
    assert_eq!((media.z, battery.z, toast.z), (0.0, 0.0, 0.0));
    assert!(toast.x < battery.x && battery.x > width * 0.5);

    // Edge alignment across the wrist plate and the three satellites.
    let wrist_right = width * 0.5;
    let wrist_left = -width * 0.5;
    let wrist_top = top;
    let wrist_bottom = -top;
    let media_bottom = media.y - 116.0 * 0.5 * px;
    let battery_left = battery.x - 424.0 * 0.5 * px;
    let battery_top = battery.y + 424.0 * 0.5 * px;
    let battery_bottom = battery.y - 424.0 * 0.5 * px;
    let toast_right = toast.x + 424.0 * 0.5 * px;
    let toast_bottom = toast.y - 468.0 * 0.5 * px;
    assert!(close(media_bottom - wrist_top, 20.0 * px));
    assert!(close(battery_top, wrist_top));
    assert!(close(battery_bottom, wrist_bottom));
    assert!(close(toast_bottom, wrist_bottom));
    assert!(close(battery_left - wrist_right, 20.0 * px));
    assert!(close(wrist_left - toast_right, 20.0 * px));

    let media_closed = satellite_local_offset(OverlayId::WristMedia, width, 0.0);
    let battery_closed = satellite_local_offset(OverlayId::WristBattery, width, 0.0);
    let toast_closed = satellite_local_offset(OverlayId::WristToast, width, 0.0);
    let (dm, db, dt) = (
        media_closed - media,
        battery_closed - battery,
        toast_closed - toast,
    );
    assert!(close(dm.y, -MEDIA_SLIDE_Y_M) && close(dm.x, 0.0));
    assert!(close(db.x, -BATTERY_SLIDE_X_M) && close(db.y, 0.0));
    assert!(close(dt.x, TOAST_SLIDE_X_M) && close(dt.y, 0.0));
    assert_eq!(Vec3::new(dt.x, dt.y, dt.z).z, 0.0);

    for bad_width in [0.0, -0.12, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        for target in [
            OverlayId::WristMedia,
            OverlayId::WristBattery,
            OverlayId::WristToast,
        ] {
            assert_eq!(satellite_width_meters(target, bad_width), 0.0);
            assert_eq!(satellite_local_offset(target, bad_width, 1.0), Vec3::ZERO);
        }
    }
}
