use domain::{
    DeviceBattery, DeviceRole, Hand, KeyboardLayoutKind, KeyboardSize, Language,
    MAX_TRACKED_DEVICES, ThemeName, WallClockKey, WristButtonAction, WristToast, WristView,
};
use ui_renderer::{DirtyRect, FontCache, WristRenderSnapshot, WristRenderer};

use crate::common::{palette_with, premul_ok};
use crate::{Lcg, changed_outside};

const WRIST_ACTIONS: [WristButtonAction; 15] = [
    WristButtonAction::AddWindow,
    WristButtonAction::ToggleDesktop,
    WristButtonAction::ToggleKeyboard,
    WristButtonAction::ResetPose,
    WristButtonAction::ToggleQuickSettings,
    WristButtonAction::ToggleBatteryDetail,
    WristButtonAction::CycleTheme,
    WristButtonAction::ToggleReduceTransparency,
    WristButtonAction::AdjustDiagonal(-1),
    WristButtonAction::AdjustDiagonal(1),
    WristButtonAction::ToggleKeyboardLayout,
    WristButtonAction::CycleKeyboardSize,
    WristButtonAction::ToggleWristHand,
    WristButtonAction::ToggleBlockVrInput,
    WristButtonAction::ToggleLanguage,
];

fn random_snapshot(rng: &mut Lcg) -> WristRenderSnapshot {
    let mut batteries = [DeviceBattery::default(); MAX_TRACKED_DEVICES];
    for b in &mut batteries {
        *b = DeviceBattery {
            present: rng.bool(),
            level: rng.below(101) as f32 / 100.0,
            is_charging: rng.bool(),
        };
    }
    let toast = match rng.below(3) {
        0 => None,
        1 => Some(WristToast::low_battery(
            rng.pick(&[
                DeviceRole::Hmd,
                DeviceRole::LeftController,
                DeviceRole::RightController,
                DeviceRole::Tracker(0),
            ]),
            rng.below(101) as u8,
        )),
        _ => Some(WristToast::notice("battery notice")),
    };
    WristRenderSnapshot {
        clock: WallClockKey::new(
            12,
            21,
            rng.below(7) as u8,
            rng.below(24) as u8,
            rng.below(60) as u8,
        ),
        view: rng.pick(&[
            WristView::Home,
            WristView::BatteryDetail,
            WristView::QuickSettings,
        ]),
        hovered: if rng.bool() {
            Some(rng.pick(&WRIST_ACTIONS))
        } else {
            None
        },
        pressed: if rng.bool() {
            Some(rng.pick(&WRIST_ACTIONS))
        } else {
            None
        },
        active_toast: toast,
        batteries,
        desktop_visible: rng.bool(),
        keyboard_visible: rng.bool(),
        can_add_window: rng.bool(),
        theme_name: ThemeName::from("charcoal").expect("charcoal theme"),
        reduce_transparency: false,
        diagonal_meters: 0.5 + rng.below(200) as f32 / 100.0,
        keyboard_layout: rng.pick(&[KeyboardLayoutKind::Jis, KeyboardLayoutKind::Us]),
        keyboard_size: rng.pick(&[
            KeyboardSize::Minimum,
            KeyboardSize::Compact,
            KeyboardSize::FullSize,
        ]),
        wrist_hand: rng.pick(&[Hand::Left, Hand::Right]),
        block_vr_input: rng.bool(),
        language: rng.pick(&[Language::Ja, Language::En]),
    }
}

#[test]
fn wrist_random_walk_matches_full_redraw_and_confines_changes_to_dirty() {
    let palette = palette_with("charcoal", false, 1.0);
    let mut fonts = FontCache::new();
    let mut incremental = WristRenderer::new();
    let mut reference = WristRenderer::new();
    let mut rng = Lcg::new(0x0BAD_5EED_1234_5678);
    let (w, h) = (512_u32, 620_u32);
    let full = DirtyRect::full(w, h);
    let mut prev: Option<Vec<u8>> = None;
    let mut partial_hits = 0usize;

    for step in 0..48 {
        let snap = random_snapshot(&mut rng);
        let (dirty, frame) = {
            let out = incremental.render(&snap, &palette, &mut fonts);
            (out.dirty, out.pixels_rgba_pm.to_vec())
        };
        assert!(premul_ok(&frame), "wrist step {step}: premultiplied");
        reference.invalidate();
        let full_out = reference.render(&snap, &palette, &mut fonts);
        assert_eq!(
            frame.as_slice(),
            full_out.pixels_rgba_pm,
            "wrist step {step}: incremental != full"
        );
        if let Some(prev) = &prev {
            assert_eq!(
                changed_outside(prev, &frame, w, h, dirty),
                0,
                "wrist step {step}: changed outside dirty {dirty:?}"
            );
        }
        if !dirty.is_empty() && dirty != full {
            partial_hits += 1;
        }
        prev = Some(frame);
    }
    assert!(partial_hits > 0, "wrist partial dirty never fired");
}
