use crate::common;
use common::check_cmd;
use common::frame_support::{changed_in, pixel, rect_has_visible, rect_is_transparent};
use common::{palette_with, premul_ok};
use domain::{
    DeviceRole, Language, WRIST_TOAST_TEX_HEIGHT, WRIST_TOAST_TEX_WIDTH, WRIST_TOAST_VISIBLE_SLOTS,
    WristToast, WristToastEntry, WristToastHit,
};
use ui_renderer::{
    ALL_ICONS, FontCache, IconId, ToastCardContent, WristToastRenderSnapshot, WristToastRenderer,
    i18n, icon_commands,
};

const SAT_W: u32 = WRIST_TOAST_TEX_WIDTH;
const CARD0_RECT: (u32, u32, u32, u32) = (0, 56, 408, 128);
const CARD0_TOP_RIGHT: (u32, u32, u32, u32) = (320, 62, 84, 34);
const CARD0_ICON_AREA: (u32, u32, u32, u32) = (12, 68, 60, 60);

fn solid_icon_48(r: u8, g: u8, b: u8, a: u8) -> Vec<u8> {
    let mut px = Vec::with_capacity(48 * 48 * 4);
    for _ in 0..(48 * 48) {
        px.extend_from_slice(&[r, g, b, a]);
    }
    px
}

fn win_entry(id: u32, os_id: u32, received_at_ms: u64) -> [Option<WristToastEntry>; 3] {
    [
        Some(WristToastEntry {
            id,
            toast: WristToast::windows(os_id),
            received_at_ms,
        }),
        None,
        None,
    ]
}

fn render_win_card(
    renderer: &mut WristToastRenderer,
    fonts: &mut FontCache,
    now_ms: u64,
    card: ToastCardContent<'_>,
    hovered: Option<WristToastHit>,
    language: Language,
) -> Vec<u8> {
    let pal = palette_with("charcoal", false, 1.0);
    let snap = WristToastRenderSnapshot {
        entries: win_entry(1, 10, 1_000),
        windows_cards: [Some(card), None, None],
        now_ms,
        total_count: 1,
        scroll_row: 0,
        hovered,
        pressed: None,
        language,
    };
    let out = renderer.render(&snap, &pal, fonts);
    assert_eq!(
        (out.width, out.height),
        (WRIST_TOAST_TEX_WIDTH, WRIST_TOAST_TEX_HEIGHT)
    );
    assert!(premul_ok(out.pixels_rgba_pm));
    out.pixels_rgba_pm.to_vec()
}

#[test]
fn notification_icons_and_localized_strings_exist() {
    assert!(ALL_ICONS.contains(&IconId::Bell) && ALL_ICONS.contains(&IconId::BatteryLow));
    for icon in [IconId::Bell, IconId::BatteryLow] {
        let cmds = icon_commands(icon);
        assert!(!cmds.is_empty(), "{icon:?} must have path commands");
        cmds.iter().for_each(|&cmd| check_cmd(cmd, icon));
    }
    for lang in [Language::Ja, Language::En] {
        let s = i18n::strings(lang);
        let all = [
            &s.low_battery_title,
            &s.low_battery_subtitle,
            &s.time_now,
            &s.time_min_suffix,
            &s.time_hour_suffix,
        ];
        assert!(all.iter().all(|t| !t.is_empty()));
    }
}

#[test]
fn windows_card_icon_fallback_and_wrapping_body_stay_within_bounds() {
    let (mut r, mut f) = (WristToastRenderer::new(), FontCache::new());
    let icon = solid_icon_48(20, 140, 220, 255);
    let body = "This is a very long notification body intended to wrap across two lines and truncate gracefully with ellipsis when exceeding available width.";
    let mk = |ic| ToastCardContent {
        title: "Build Finished",
        subtitle: "Cargo",
        body,
        icon_rgba_pm: ic,
    };
    let with_icon = render_win_card(&mut r, &mut f, 1_000, mk(Some(&icon)), None, Language::En);
    let fallback = render_win_card(&mut r, &mut f, 1_000, mk(None), None, Language::En);
    assert!(rect_has_visible(&with_icon, SAT_W, CARD0_ICON_AREA));
    assert!(rect_has_visible(&fallback, SAT_W, CARD0_ICON_AREA));
    assert!(changed_in(&with_icon, &fallback, SAT_W, CARD0_ICON_AREA) > 0);
    assert!(rect_is_transparent(&with_icon, SAT_W, (0, 184, 408, 14)));
    assert_eq!(pixel(&with_icon, SAT_W, 0, 0)[3], 0);
}

#[test]
fn relative_timestamp_updates_and_switches_to_close_button_on_hover() {
    let (mut r, mut f) = (WristToastRenderer::new(), FontCache::new());
    let c = ToastCardContent {
        title: "Message",
        subtitle: "ChatApp",
        body: "Ping",
        icon_rgba_pm: None,
    };
    let now_en = render_win_card(&mut r, &mut f, 1_000, c, None, Language::En);
    let mins_en = render_win_card(&mut r, &mut f, 121_000, c, None, Language::En);
    let hours_en = render_win_card(&mut r, &mut f, 7_201_000, c, None, Language::En);
    let now_ja = render_win_card(&mut r, &mut f, 1_000, c, None, Language::Ja);
    let hov_x = render_win_card(
        &mut r,
        &mut f,
        1_000,
        c,
        Some(WristToastHit::DismissSlot(0)),
        Language::En,
    );
    let hov_c = render_win_card(
        &mut r,
        &mut f,
        1_000,
        c,
        Some(WristToastHit::Card(0)),
        Language::En,
    );
    assert!(changed_in(&now_en, &mins_en, SAT_W, CARD0_TOP_RIGHT) > 0);
    assert!(changed_in(&mins_en, &hours_en, SAT_W, CARD0_TOP_RIGHT) > 0);
    assert!(changed_in(&now_en, &now_ja, SAT_W, CARD0_TOP_RIGHT) > 0);
    assert!(changed_in(&now_en, &hov_x, SAT_W, CARD0_TOP_RIGHT) > 0);
    assert!(changed_in(&now_en, &hov_c, SAT_W, CARD0_TOP_RIGHT) > 0);
}

#[test]
fn from_state_and_low_battery_card_render_cleanly() {
    let cfg = domain::AppConfig::default();
    let mut state = domain::AppState::new(cfg, domain::MonitorLayout::default());
    state
        .wrist
        .push_toast(WristToast::low_battery(DeviceRole::Hmd, 15), 1_000);
    let snap = WristToastRenderSnapshot::from_state(&state);
    assert_eq!(snap.total_count, 1);

    let mut renderer = WristToastRenderer::new();
    let mut fonts = FontCache::new();
    let palette = palette_with("charcoal", false, 1.0);
    let out = renderer.render(&snap, &palette, &mut fonts);
    assert!(premul_ok(out.pixels_rgba_pm));
    assert!(rect_has_visible(out.pixels_rgba_pm, SAT_W, CARD0_RECT));

    let with_cards = WristToastRenderSnapshot::from_state_with_cards(
        &state,
        61_000,
        [None; WRIST_TOAST_VISIBLE_SLOTS],
    );
    assert_eq!(with_cards.now_ms, 61_000);
}

#[test]
fn renderer_cache_skips_same_minute_and_redraws_on_minute_icon_and_skips_after_hour() {
    let (mut r, mut f) = (WristToastRenderer::new(), FontCache::new());
    let card_a = ToastCardContent {
        title: "Ping",
        subtitle: "App",
        body: "Body",
        icon_rgba_pm: None,
    };
    let _ = render_win_card(&mut r, &mut f, 1_000, card_a, None, Language::En);
    assert_eq!(r.render_count(), 1);
    // Same minute -> cache hit.
    let _ = render_win_card(&mut r, &mut f, 30_000, card_a, None, Language::En);
    assert_eq!(r.render_count(), 1);
    // Next minute -> redraw.
    let _ = render_win_card(&mut r, &mut f, 61_000, card_a, None, Language::En);
    assert_eq!(r.render_count(), 2);
    // Icon change -> redraw.
    let icon = solid_icon_48(10, 200, 100, 255);
    let card_b = ToastCardContent {
        icon_rgba_pm: Some(&icon),
        ..card_a
    };
    let _ = render_win_card(&mut r, &mut f, 61_000, card_b, None, Language::En);
    assert_eq!(r.render_count(), 3);
    // After 1 hour, minute ticks within the same hour skip redraw.
    let _ = render_win_card(&mut r, &mut f, 3_601_000, card_b, None, Language::En);
    assert_eq!(r.render_count(), 4);
    let _ = render_win_card(&mut r, &mut f, 3_661_000, card_b, None, Language::En);
    assert_eq!(r.render_count(), 4);
}
