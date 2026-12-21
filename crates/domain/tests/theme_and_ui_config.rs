use domain::{
    AppConfig, BORDER_WIDTH_PX, KEY_GAP_PX, KEY_RADIUS_PX, KeyboardSize, MIN_HIT_TARGET_PT,
    PANEL_RADIUS_PX, REDUCE_TRANSPARENCY_MIN_ALPHA, Rgba8, ThemeName, ThemePalette, UiConfig,
    WRIST_CARD_RADIUS_PX, builtin_theme_spec,
};

fn hex(value: &str) -> Rgba8 {
    Rgba8::parse_hex(value).expect("valid test hex color")
}

macro_rules! check_override {
    ($($field:ident => $hex:expr),+ $(,)?) => {
        $(
            let mut spec = builtin_theme_spec("charcoal").unwrap();
            spec.$field = Some(hex($hex));
            assert_eq!(ThemePalette::resolve(&spec, &UiConfig::default()).$field, hex($hex));
        )+
    };
}

const BUILTIN_COLORS: &str = "charcoal #1016248C #FFFFFF14 #FFFFFF0A #FFFFFF14 #F4F6FA #F4F6FA99 #5DCAA5 #0E141B #EF9F27 #F09595
paper #F2F1ECB8 #1A1C2012 #1A1C200A #1A1C2022 #1C1E22 #1C1E2299 #1D8A6B #F7F7F5 #B86E00 #C93B3B
stone #23201CA6 #FAF6F016 #FAF6F00C #FAF6F01A #F6F2EC #F6F2EC99 #8AB89F #1C1A17 #E3A64B #E07A7A
midnight #0B1120B3 #DCE8FF14 #DCE8FF0A #9BB8FF1F #EFF4FF #EFF4FF99 #6CA8FF #0B1120 #F2B34B #F28B8B";

#[test]
fn hex_parser_accepts_rrggbb_and_rrggbbaa_with_trim_and_case() {
    let valid = [
        ("#112233", [0x11, 0x22, 0x33, 0xFF]),
        ("#aAbBcCdD", [0xAA, 0xBB, 0xCC, 0xDD]),
        ("  #0a1B2c3D\t\n", [0x0A, 0x1B, 0x2C, 0x3D]),
    ];
    for (raw, [r, g, b, a]) in valid {
        assert_eq!(Rgba8::parse_hex(raw), Some(Rgba8::new(r, g, b, a)));
    }
    for raw in "|123456|#12345|#1234567|#GGGGGG|#123456789|#".split('|') {
        assert_eq!(Rgba8::parse_hex(raw), None, "raw={raw:?}");
    }
    assert_eq!(Rgba8::parse_hex("#+1+2+3"), None);
    assert_eq!(Rgba8::parse_hex("#+1+2+3+4"), None);
}

#[test]
fn builtin_themes_match_exact_spec_colors_and_laser_charging_defaults() {
    let ui = UiConfig::default();
    for line in BUILTIN_COLORS.lines() {
        let mut parts = line.split_whitespace();
        let name = parts.next().expect("theme name");
        let expected: Vec<Rgba8> = parts.map(hex).collect();
        assert_eq!(expected.len(), 10, "theme={name}");
        let e = &expected;
        let spec = builtin_theme_spec(name).expect("builtin theme spec");
        let p = ThemePalette::builtin(name, &ui).expect("builtin palette");
        assert_eq!(p, ThemePalette::resolve(&spec, &ui));
        assert_eq!((p.panel_bg, p.surface), (e[0], e[1]), "theme={name}");
        assert_eq!((p.surface_muted, p.border), (e[2], e[3]), "theme={name}");
        assert_eq!((p.text_primary, p.text_secondary), (e[4], e[5]));
        assert_eq!((p.accent, p.accent_text), (e[6], e[7]), "theme={name}");
        assert_eq!((p.warning, p.danger), (e[8], e[9]), "theme={name}");
        assert_eq!(p.laser, p.accent);
        assert_eq!(p.charging, p.accent);
    }
}

#[test]
fn luminance_threshold_selects_dark_or_light_glass_tokens() {
    let ui = UiConfig::default();
    for dark in ["charcoal", "stone", "midnight"] {
        let p = ThemePalette::builtin(dark, &ui).unwrap();
        assert_eq!(p.glass_sheen_top, hex("#FFFFFF24"), "theme={dark}");
        assert_eq!(p.glass_sheen_bottom, hex("#FFFFFF0A"), "theme={dark}");
        assert_eq!(p.glass_edge_top, hex("#FFFFFF47"), "theme={dark}");
        assert_eq!(p.glass_edge_bottom, hex("#FFFFFF0D"), "theme={dark}");
        assert_eq!(p.text_shadow, hex("#00000059"), "theme={dark}");
    }
    let paper = ThemePalette::builtin("paper", &ui).unwrap();
    assert_eq!(paper.glass_sheen_top, hex("#FFFFFF7A"));
    assert_eq!(paper.glass_sheen_bottom, hex("#0000000D"));
    assert_eq!(paper.glass_edge_top, hex("#FFFFFFCC"));
    assert_eq!(paper.glass_edge_bottom, hex("#00000017"));
    assert_eq!(paper.text_shadow, hex("#00000000"));

    let base = builtin_theme_spec("charcoal").unwrap();
    assert!(hex("#BBBBBB").relative_luminance() < 0.5);
    assert!(hex("#BCBCBC").relative_luminance() >= 0.5);
    let boundary = [
        ("#BBBBBB", "#FFFFFF24", "#00000059"),
        ("#BCBCBC", "#FFFFFF7A", "#00000000"),
    ];
    for (gray, top, shadow) in boundary {
        let mut spec = base;
        spec.panel_bg = hex(gray);
        let p = ThemePalette::resolve(&spec, &ui);
        assert_eq!(p.glass_sheen_top, hex(top), "gray={gray}");
        assert_eq!(p.text_shadow, hex(shadow), "gray={gray}");
    }
}

#[test]
fn explicit_theme_spec_overrides_take_precedence_over_auto_derivation() {
    check_override!(
        surface_hover => "#22334455", surface_pressed => "#66778899",
        laser => "#11223344", charging => "#55667788",
        border_hover => "#AABBCCDD", glass_sheen_top => "#01020304",
        glass_sheen_bottom => "#05060708", glass_edge_top => "#090A0B0C",
        glass_edge_bottom => "#0D0E0F10", text_shadow => "#11121314",
    );
}

#[test]
fn ui_adjustments_compose_transparency_opacity_and_border_strength() {
    let default_ui = UiConfig::default();
    let b = ThemePalette::builtin("charcoal", &default_ui).unwrap();
    let mut ui = default_ui;
    ui.reduce_transparency = true;
    let reduced = ThemePalette::builtin("charcoal", &ui).unwrap();
    assert!(reduced.panel_bg.a() >= REDUCE_TRANSPARENCY_MIN_ALPHA);
    assert_eq!(reduced.glass_sheen_top.a(), b.glass_sheen_top.a() / 2);
    assert_eq!(reduced.glass_sheen_bottom.a(), b.glass_sheen_bottom.a() / 2);

    ui = default_ui;
    ui.panel_opacity = 0.5;
    let half = ThemePalette::builtin("charcoal", &ui).unwrap();
    assert_eq!(half.panel_bg.a(), b.panel_bg.a() / 2);
    ui.reduce_transparency = true;
    let half_reduced = ThemePalette::builtin("charcoal", &ui).unwrap();
    assert!(half_reduced.panel_bg.a() >= REDUCE_TRANSPARENCY_MIN_ALPHA);

    ui = default_ui;
    ui.border_strength = 0.0;
    let none = ThemePalette::builtin("charcoal", &ui).unwrap();
    assert_eq!((none.border.a(), none.border_hover.a()), (0, 0));
    ui.border_strength = 2.0;
    let strong = ThemePalette::builtin("charcoal", &ui).unwrap();
    assert_eq!(strong.border.a(), b.border.a() * 2);
    assert!(strong.border.a() > b.border.a());
    let mut high_alpha = builtin_theme_spec("charcoal").unwrap();
    high_alpha.border = Rgba8::new(255, 255, 255, 200);
    assert_eq!(ThemePalette::resolve(&high_alpha, &ui).border.a(), 255);

    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        ui = default_ui;
        ui.panel_opacity = bad;
        ui.border_strength = bad;
        let resolved = ThemePalette::builtin("charcoal", &ui).unwrap();
        assert_eq!(resolved, b, "non-finite value={bad}");
    }
}

#[test]
fn default_config_validates_and_ui_and_keyboard_fields_match_spec() {
    let cfg = AppConfig::default();
    assert_eq!(cfg.validate(), Ok(()));
    assert_eq!(cfg.ui.theme.as_str(), "charcoal");
    assert!(!cfg.ui.reduce_transparency);
    assert_eq!((cfg.ui.panel_opacity, cfg.ui.border_strength), (1.0, 1.0));
    assert!(cfg.ui.show_opacity_button);
    assert_eq!(cfg.keyboard.size, KeyboardSize::Compact);
    assert_eq!(KeyboardSize::default(), KeyboardSize::Compact);
    let ui = UiConfig::default();
    assert!(ThemePalette::builtin("nonexistent", &ui).is_none());
    assert!(ThemePalette::builtin("Charcoal", &ui).is_none());
    let charcoal = ThemePalette::builtin("charcoal", &ui).unwrap();
    assert_eq!(ThemePalette::default_charcoal(&ui), charcoal);
}

#[test]
fn ui_config_rejects_out_of_range_non_finite_and_blank_theme() {
    let bad = "0.299 1.0|1.001 1.0|NaN 1.0|1.0 -0.001|1.0 2.001|1.0 NaN|1.0 inf";
    for pair in bad.split('|') {
        let mut vals = pair.split_whitespace().map(|v| v.parse::<f32>().unwrap());
        let (opacity, strength) = (vals.next().unwrap(), vals.next().unwrap());
        let mut cfg = AppConfig::default();
        cfg.ui.panel_opacity = opacity;
        cfg.ui.border_strength = strength;
        assert!(
            cfg.validate().is_err(),
            "opacity={opacity}, strength={strength}"
        );
    }
    for blank in ["", "   ", "\t\n"] {
        let mut cfg = AppConfig::default();
        cfg.ui.theme = ThemeName::from(blank).unwrap();
        assert!(cfg.validate().is_err(), "blank theme={blank:?}");
    }
    for (opacity, strength) in [(0.3_f32, 0.0_f32), (1.0, 2.0)] {
        let mut cfg = AppConfig::default();
        cfg.ui.panel_opacity = opacity;
        cfg.ui.border_strength = strength;
        assert_eq!(cfg.validate(), Ok(()), "inclusive boundary must pass");
    }
}

#[test]
fn ui_token_constants_match_design_spec() {
    assert_eq!((PANEL_RADIUS_PX, WRIST_CARD_RADIUS_PX), (14.0, 28.0));
    assert_eq!((KEY_RADIUS_PX, KEY_GAP_PX), (6.0, 5.0));
    assert_eq!((BORDER_WIDTH_PX, MIN_HIT_TARGET_PT), (1.0, 60.0));
    assert_eq!(REDUCE_TRANSPARENCY_MIN_ALPHA, 224);
}
