use crate::common::wrist_support::{
    changed_in, changed_outside, clock, pixel, render_with_new, snapshot,
};
use crate::common::{palette_with, premul_ok};
use domain::{DeviceBattery, WRIST_HOME_BATTERY_HIT_RECT};
use ui_renderer::WristRenderSnapshot;

fn bat(level: f32, is_charging: bool) -> DeviceBattery {
    DeviceBattery {
        present: true,
        level,
        is_charging,
    }
}

fn ink_x_span(base: &[u8], frame: &[u8]) -> Option<(u32, u32)> {
    let (rx, ry, rw, rh) = WRIST_HOME_BATTERY_HIT_RECT;
    let mut span: Option<(u32, u32)> = None;
    for y in ry..ry + rh {
        for x in rx..rx + rw {
            if pixel(base, x, y) != pixel(frame, x, y) {
                span = Some(match span {
                    Some((min_x, max_x)) => (min_x.min(x), max_x.max(x)),
                    None => (x, x),
                });
            }
        }
    }
    span
}

fn assert_pill_centered(label: &str, snap: &WristRenderSnapshot, tolerance: i32) -> (u32, u32) {
    let palette = palette_with("charcoal", false, 1.0);
    let base_snap = snapshot(clock(12, 34));
    let (base, _, _) = render_with_new(&base_snap, &palette);
    let (frame, _, _) = render_with_new(snap, &palette);

    assert!(premul_ok(&frame), "{label}: non-premultiplied frame");
    assert_eq!(
        changed_outside(&base, &frame, WRIST_HOME_BATTERY_HIT_RECT),
        0,
        "{label}: ink escaped WRIST_HOME_BATTERY_HIT_RECT"
    );
    assert!(
        changed_in(&base, &frame, WRIST_HOME_BATTERY_HIT_RECT) > 0,
        "{label}: expected battery ink but none rendered"
    );

    let (min_x, max_x) = ink_x_span(&base, &frame).expect("ink x span");
    let (fx, _, fw, _) = WRIST_HOME_BATTERY_HIT_RECT;
    let left_pad = min_x - fx;
    let right_pad = (fx + fw - 1) - max_x;
    let delta = (i32::try_from(left_pad).expect("pad fits i32")
        - i32::try_from(right_pad).expect("pad fits i32"))
    .abs();
    assert!(
        delta <= tolerance,
        "{label}: unbalanced pill padding left={left_pad} right={right_pad} delta={delta} tol={tolerance}"
    );
    (left_pad, right_pad)
}

#[test]
fn charging_100_percent_pill_content_is_horizontally_centered() {
    let mut snap = snapshot(clock(12, 34));
    snap.batteries[0] = bat(1.0, true);
    let (left_pad, right_pad) = assert_pill_centered("charging 100%", &snap, 6);
    assert!(
        right_pad >= 14,
        "charging 100% still looks right-aligned: left={left_pad} right={right_pad}"
    );
}

#[test]
fn discharging_100_percent_pill_content_is_horizontally_centered() {
    let mut snap = snapshot(clock(12, 34));
    snap.batteries[0] = bat(1.0, false);
    assert_pill_centered("discharging 100%", &snap, 4);
}

#[test]
fn absent_hmd_with_other_device_centers_fallback_percent_text() {
    let mut snap = snapshot(clock(12, 34));
    snap.batteries[1] = bat(0.75, false);
    assert_pill_centered("absent HMD --%", &snap, 4);
}
