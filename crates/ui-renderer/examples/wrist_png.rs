use domain::{
    DeviceBattery, Language, MAX_TRACKED_DEVICES, ThemePalette, UiConfig, WallClockKey,
    WristButtonAction,
};
use tiny_skia::{IntSize, Pixmap};
use ui_renderer::{FontCache, WristRenderSnapshot, WristRenderer};

type Error = Box<dyn std::error::Error>;

const OUT_DIR: &str = "target/wrist";

fn at(minute: u8) -> WallClockKey {
    WallClockKey::new(12, 31, 4, 15, minute)
}

fn hmd(battery: DeviceBattery) -> [DeviceBattery; MAX_TRACKED_DEVICES] {
    let mut all = [DeviceBattery::default(); MAX_TRACKED_DEVICES];
    all[0] = battery;
    all
}

fn level(level: f32) -> DeviceBattery {
    DeviceBattery {
        present: true,
        level,
        is_charging: false,
    }
}

fn base() -> WristRenderSnapshot {
    WristRenderSnapshot {
        clock: at(41),
        hovered: None,
        pressed: None,
        media_player_visible: true,
        battery_detail_open: false,
        batteries: hmd(level(0.68)),
        desktop_visible: true,
        keyboard_visible: true,
        can_add_window: true,
        settings_visible: false,
        language: Language::Ja,
    }
}

fn cases() -> [(&'static str, WristRenderSnapshot); 7] {
    let base = base();
    let charging = DeviceBattery {
        is_charging: true,
        ..level(1.0)
    };
    [
        ("dock_some_on", base),
        (
            "dock_all_off",
            WristRenderSnapshot {
                media_player_visible: false,
                desktop_visible: false,
                keyboard_visible: false,
                ..base
            },
        ),
        (
            "dock_on_hover",
            WristRenderSnapshot {
                hovered: Some(WristButtonAction::ToggleKeyboard),
                ..base
            },
        ),
        (
            "battery_charging",
            WristRenderSnapshot {
                batteries: hmd(charging),
                ..base
            },
        ),
        (
            "battery_low",
            WristRenderSnapshot {
                batteries: hmd(level(0.15)),
                ..base
            },
        ),
        (
            "battery_unknown",
            WristRenderSnapshot {
                batteries: hmd(DeviceBattery::default()),
                ..base
            },
        ),
        (
            "clock_next_minute",
            WristRenderSnapshot {
                clock: at(42),
                ..base
            },
        ),
    ]
}

fn save(
    path: &str,
    snap: &WristRenderSnapshot,
    palette: &ThemePalette,
    fonts: &mut FontCache,
) -> Result<(), Error> {
    let mut renderer = WristRenderer::new();
    let out = renderer.render(snap, palette, fonts);
    let size = IntSize::from_wh(out.width, out.height).ok_or("invalid size")?;
    let pixmap = Pixmap::from_vec(out.pixels_rgba_pm.to_vec(), size).ok_or("invalid pixels")?;
    pixmap.save_png(path)?;
    Ok(())
}

fn main() -> Result<(), Error> {
    std::fs::create_dir_all(OUT_DIR)?;
    let ui = UiConfig::default();
    let mut fonts = FontCache::new();
    for theme in ["charcoal", "paper"] {
        let palette = ThemePalette::builtin(theme, &ui).ok_or("unknown theme")?;
        for (name, snap) in cases() {
            let path = format!("{OUT_DIR}/{theme}_{name}.png");
            save(&path, &snap, &palette, &mut fonts)?;
        }
    }
    Ok(())
}
