use app::{PendingToastQueue, UiBridge, tick_with_polled_input};
use domain::{
    AppConfig, AppState, DeviceBattery, DeviceRole, FrameInput, Language, MAX_TRACKED_DEVICES,
    MAX_WRIST_TOASTS, MediaTickState, MonitorLayout, ThemePalette, UiConfig,
    WRIST_BATTERY_TEX_HEIGHT, WRIST_BATTERY_TEX_WIDTH, WRIST_MEDIA_SEEK_DIRTY_RECT,
    WRIST_MEDIA_TEX_HEIGHT, WRIST_MEDIA_TEX_WIDTH, WRIST_TOAST_TEX_HEIGHT, WRIST_TOAST_TEX_WIDTH,
    WallClockKey, WristConfig, WristToast, new_command_buffer,
};
use glam::{Affine3A, Vec3};
use ui_renderer::{
    DirtyRect, WristBatteryRenderSnapshot, WristMediaRenderSnapshot, WristToastRenderSnapshot,
};

fn visible_frame(now_ms: u64) -> FrameInput {
    let mut frame = FrameInput {
        now_ms,
        dt_secs: 1.0 / 90.0,
        hmd_pose: Affine3A::IDENTITY,
        ..Default::default()
    };
    frame.left.valid = true;
    frame.left.pose = Affine3A::from_translation(Vec3::new(0.0, 0.0, -0.4));
    frame
}

fn media_snap(position_secs: u32) -> WristMediaRenderSnapshot<'static> {
    WristMediaRenderSnapshot {
        has_session: true,
        is_playing: true,
        can_seek: true,
        position_secs,
        duration_secs: 180,
        generation: 7,
        title: "Test Song",
        artist: "Test Artist",
        artwork_rgba_pm: None,
        hovered: None,
        pressed: None,
        language: Language::Ja,
    }
}

#[test]
fn wrist_config_media_player_visible_defaults_false_and_round_trips() {
    assert!(!AppConfig::default().wrist.media_player_visible);

    // Legacy `[wrist]` tables without `media_player_visible` must stay compatible.
    let legacy = "[wrist]\nenabled = true\nhand = \"left\"\nbattery_poll_sec = 15\n";
    let parsed: AppConfig = toml::from_str(legacy).expect("legacy wrist config parses");
    assert_eq!(parsed.wrist, WristConfig::default());
    assert!(!parsed.wrist.media_player_visible);

    for visible in [false, true] {
        let mut cfg = AppConfig::default();
        cfg.wrist.media_player_visible = visible;
        let encoded = toml::to_string_pretty(&cfg).expect("serialize config");
        assert!(encoded.contains("media_player_visible"));
        let decoded: AppConfig = toml::from_str(&encoded).expect("deserialize config");
        assert_eq!(decoded, cfg);
        assert_eq!(decoded.wrist.media_player_visible, visible);
    }
}

#[test]
fn pending_toast_queue_is_fifo_16_and_tick_drains_one_toast_and_media_state() {
    assert_eq!(MAX_WRIST_TOASTS, 16);
    let mut cfg = AppConfig::default();
    cfg.wrist.offset_x = 0.0;
    cfg.wrist.offset_y = 0.0;
    cfg.wrist.offset_z = 0.0;
    cfg.wrist.rotation_x_deg = 0.0;
    let mut state = AppState::new(cfg, MonitorLayout::default());
    let mut cmds = new_command_buffer();
    let mut queue = PendingToastQueue::new();
    for pct in 0..(MAX_WRIST_TOASTS as u8 + 2) {
        queue.push(WristToast::low_battery(DeviceRole::Hmd, pct));
    }
    assert_eq!(queue.len(), 16);
    let clock = WallClockKey::new(12, 21, 1, 9, 30);
    let media = MediaTickState {
        generation: 7,
        has_session: true,
        is_playing: true,
        can_seek: true,
        position_secs: 42,
        duration_secs: 180,
    };

    for (tick_idx, expected_pct) in (2..(MAX_WRIST_TOASTS as u8 + 2)).enumerate() {
        let frame = visible_frame(1_000 + tick_idx as u64 * 100);
        tick_with_polled_input(
            &mut state,
            &cfg,
            Ok::<_, &str>(frame),
            media,
            &mut queue,
            || clock,
            &mut cmds,
        )
        .expect("polled frame must succeed");
        assert_eq!(state.wrist.toast_list.len(), tick_idx + 1);
        let newest = state.wrist.toast_list.entry_at(0).expect("newest toast");
        assert_eq!(
            newest.toast,
            WristToast::low_battery(DeviceRole::Hmd, expected_pct)
        );
    }
    assert!(queue.is_empty());
    assert_eq!(queue.pop_front(), None);
    assert_eq!(state.wrist.last_media, media);
}

#[test]
fn ui_bridge_renders_wrist_satellite_outputs_with_dimensions_and_dirty_rects() {
    let charcoal = ThemePalette::builtin("charcoal", &UiConfig::default()).expect("charcoal");
    let mut bridge = UiBridge::new(charcoal, 0);
    let empty_state = AppState::new(AppConfig::default(), MonitorLayout::default());

    let mut media = media_snap(10);
    {
        let out = bridge.render_wrist_media_output(&media);
        let dims = (out.width, out.height);
        assert_eq!(dims, (WRIST_MEDIA_TEX_WIDTH, WRIST_MEDIA_TEX_HEIGHT));
        assert_eq!(dims, (512, 116));
        assert_eq!(out.dirty, DirtyRect::full(512, 116));
    }
    assert!(bridge.render_wrist_media_output(&media).dirty.is_empty());
    media.position_secs = 11;
    assert_eq!(
        bridge.render_wrist_media_output(&media).dirty,
        DirtyRect::from_tuple(WRIST_MEDIA_SEEK_DIRTY_RECT)
    );

    assert_eq!(MAX_TRACKED_DEVICES, 16);
    let mut batteries = [DeviceBattery::default(); MAX_TRACKED_DEVICES];
    let present = DeviceBattery {
        present: true,
        level: 0.84,
        ..Default::default()
    };
    batteries[0] = present;
    let mut battery = WristBatteryRenderSnapshot::from_state(&empty_state);
    battery.batteries = batteries;
    {
        let out = bridge.render_wrist_battery_output(&battery);
        let dims = (out.width, out.height);
        assert_eq!(dims, (WRIST_BATTERY_TEX_WIDTH, WRIST_BATTERY_TEX_HEIGHT));
        assert_eq!(dims, (424, 424));
        assert_eq!(out.dirty, DirtyRect::full(424, 424));
    }

    let toast = WristToastRenderSnapshot::from_state(&empty_state);
    let out = bridge.render_wrist_toast_output(&toast);
    let dims = (out.width, out.height);
    assert_eq!(dims, (WRIST_TOAST_TEX_WIDTH, WRIST_TOAST_TEX_HEIGHT));
    assert_eq!(dims, (424, 468));
    assert_eq!(out.dirty, DirtyRect::full(424, 468));
    assert!(out.pixels_rgba_pm.iter().all(|&b| b == 0), "transparent");
}

#[test]
fn ui_bridge_reports_theme_changes_and_satellite_texture_rebuild_state() {
    let ui = UiConfig::default();
    let charcoal = ThemePalette::builtin("charcoal", &ui).expect("charcoal");
    let paper = ThemePalette::builtin("paper", &ui).expect("paper");
    let mut bridge = UiBridge::new(charcoal, 0);
    assert!(bridge.needs_rebuild());

    let media = media_snap(5);
    let full = DirtyRect::full(WRIST_MEDIA_TEX_WIDTH, WRIST_MEDIA_TEX_HEIGHT);
    assert_eq!(bridge.render_wrist_media_output(&media).dirty, full);
    assert!(!bridge.sync_theme(charcoal, 0));

    assert!(bridge.sync_theme(paper, 1));
    assert_eq!(bridge.render_wrist_media_output(&media).dirty, full);
    assert!(!bridge.sync_theme(paper, 1));

    bridge.release_textures();
    assert!(bridge.needs_rebuild());
    assert_eq!(bridge.render_wrist_media_output(&media).dirty, full);
}
