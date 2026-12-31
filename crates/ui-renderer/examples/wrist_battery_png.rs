use domain::{DeviceBattery, Language, MAX_TRACKED_DEVICES, ThemePalette, UiConfig};
use tiny_skia::{IntSize, Pixmap};
use ui_renderer::{FontCache, WristBatteryRenderSnapshot, WristBatteryRenderer};

type Error = Box<dyn std::error::Error>;

const DEFAULT_OUT_DIR: &str = "target/wrist_battery";

fn device(level: f32, is_charging: bool) -> DeviceBattery {
    DeviceBattery {
        present: true,
        level,
        is_charging,
    }
}

fn battery_list(entries: &[(f32, bool)]) -> [DeviceBattery; MAX_TRACKED_DEVICES] {
    let mut all = [DeviceBattery::default(); MAX_TRACKED_DEVICES];
    for (slot, &(level, is_charging)) in all.iter_mut().zip(entries.iter()) {
        *slot = device(level, is_charging);
    }
    all
}

fn snapshot(entries: &[(f32, bool)], language: Language) -> WristBatteryRenderSnapshot {
    WristBatteryRenderSnapshot {
        batteries: battery_list(entries),
        scroll_row: 0,
        language,
    }
}

fn cases() -> [(&'static str, WristBatteryRenderSnapshot); 4] {
    let six = [
        (1.0, true),
        (0.58, false),
        (0.42, false),
        (0.15, false),
        (0.86, false),
        (0.73, false),
    ];
    let thresholds = [
        (0.0, false),
        (0.19, false),
        (0.20, false),
        (0.49, false),
        (0.50, false),
        (1.0, false),
    ];
    let scrollable = [
        (1.0, true),
        (0.88, false),
        (0.74, false),
        (0.62, false),
        (0.45, false),
        (0.31, false),
        (0.18, false),
        (0.09, false),
    ];
    [
        ("six_devices_ja", snapshot(&six, Language::Ja)),
        ("six_devices_en", snapshot(&six, Language::En)),
        ("thresholds_ja", snapshot(&thresholds, Language::Ja)),
        ("scrollable_ja", snapshot(&scrollable, Language::Ja)),
    ]
}

fn save(
    path: &str,
    snap: &WristBatteryRenderSnapshot,
    palette: &ThemePalette,
    fonts: &mut FontCache,
) -> Result<(), Error> {
    let mut renderer = WristBatteryRenderer::new();
    let out = renderer.render(snap, palette, fonts);
    let size = IntSize::from_wh(out.width, out.height).ok_or("invalid size")?;
    let pixmap = Pixmap::from_vec(out.pixels_rgba_pm.to_vec(), size).ok_or("invalid pixels")?;
    pixmap.save_png(path)?;
    Ok(())
}

fn main() -> Result<(), Error> {
    let out_dir = std::env::args()
        .nth(1)
        .unwrap_or_else(|| DEFAULT_OUT_DIR.to_string());
    std::fs::create_dir_all(&out_dir)?;
    let ui = UiConfig::default();
    let mut fonts = FontCache::new();
    for theme in ["charcoal", "paper"] {
        let palette = ThemePalette::builtin(theme, &ui).ok_or("unknown theme")?;
        for (name, snap) in cases() {
            let path = format!("{out_dir}/{theme}_{name}.png");
            save(&path, &snap, &palette, &mut fonts)?;
        }
    }
    Ok(())
}
