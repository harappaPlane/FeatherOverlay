use crate::common::wrist_support::pixel;
use domain::{DOCK_BUTTONS, DeviceBattery, Rgba8, WristButtonAction, button_px_rect};

pub fn dock_rect(action: WristButtonAction) -> (u32, u32, u32, u32) {
    let def = DOCK_BUTTONS
        .iter()
        .find(|d| d.action == action)
        .expect("dock button");
    button_px_rect(def)
}

pub fn bat(level: f32, charging: bool) -> DeviceBattery {
    DeviceBattery {
        present: true,
        level,
        is_charging: charging,
    }
}

pub fn has_full_color(frame: &[u8], rect: (u32, u32, u32, u32), color: Rgba8) -> bool {
    let (rx, ry, rw, rh) = rect;
    let want = [color.r(), color.g(), color.b(), 255];
    (ry..ry + rh).any(|y| (rx..rx + rw).any(|x| pixel(frame, x, y) == want))
}

pub fn count_tint(frame: &[u8], rect: (u32, u32, u32, u32), target: Rgba8) -> usize {
    let (rx, ry, rw, rh) = rect;
    let (tr, tg, tb) = (
        i32::from(target.r()),
        i32::from(target.g()),
        i32::from(target.b()),
    );
    let mut count = 0;
    for y in ry..ry + rh {
        for x in rx..rx + rw {
            let px = pixel(frame, x, y);
            if px[3] < 160 {
                continue;
            }
            let a = i32::from(px[3]);
            let r = (i32::from(px[0]) * 255) / a;
            let g = (i32::from(px[1]) * 255) / a;
            let b = (i32::from(px[2]) * 255) / a;
            if (r - tr).abs() <= 28 && (g - tg).abs() <= 28 && (b - tb).abs() <= 28 {
                count += 1;
            }
        }
    }
    count
}
