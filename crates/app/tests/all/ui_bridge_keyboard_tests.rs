use app::{UiBridge, rgba_pm_to_bgra_region};
use domain::{
    AppCommand, AppConfig, AppState, ControllerSample, FrameInput, KeyVisualState,
    KeyboardLayoutKind, KeyboardSize, LayoutSpec, MonitorLayout, MonitorRect, ThemePalette,
    UiConfig, new_command_buffer,
};
use glam::Affine3A;
use platform_win::DelayedReleaseQueue;
use ui_renderer::{FontCache, KeyboardRenderer};

fn single_monitor() -> MonitorLayout {
    MonitorLayout::from_monitors(&[MonitorRect {
        left: 0,
        top: 0,
        width: 1920,
        height: 1080,
        is_primary: true,
    }])
}

#[test]
fn ui_bridge_with_keyboard_initializes_empty_gpu_state_and_syncs_themes() {
    let ui = UiConfig::default();
    let charcoal = ThemePalette::builtin("charcoal", &ui).expect("charcoal");
    let paper = ThemePalette::builtin("paper", &ui).expect("paper");

    for (kind, size) in [
        (KeyboardLayoutKind::Jis, KeyboardSize::Minimum),
        (KeyboardLayoutKind::Us, KeyboardSize::Compact),
        (KeyboardLayoutKind::Jis, KeyboardSize::FullSize),
    ] {
        let mut bridge = UiBridge::with_keyboard(charcoal, 1, kind, size);
        assert_eq!(bridge.keyboard_tex_dims(), (0, 0));
        assert_eq!(bridge.delayed_keyboard_release_len(), 0);
        assert_eq!(bridge.recycle_delayed_releases(0), 0);
        assert_eq!(bridge.recycle_delayed_releases(10), 0);

        assert!(!bridge.sync_theme(charcoal, 1));
        assert!(bridge.sync_theme(paper, 2));
        assert_eq!(bridge.active_palette(), paper);
        assert_eq!(bridge.last_theme_generation(), 2);
    }
}

#[test]
fn domain_size_change_commands_drive_keyboard_render_and_bgra_subregion_upload() {
    let mut cfg = AppConfig::default();
    cfg.wrist.enabled = false;
    cfg.keyboard.layout = KeyboardLayoutKind::Jis;
    cfg.keyboard.size = KeyboardSize::Compact;

    let mut state = AppState::new(cfg, single_monitor());
    let mut cmds = new_command_buffer();
    let mut fonts = FontCache::new();
    let palette = ThemePalette::builtin("midnight", &UiConfig::default()).expect("midnight");
    let mut renderer = KeyboardRenderer::new(cfg.keyboard.layout, cfg.keyboard.size);
    let mut scratch = vec![0u8; 1464 * 424 * 4];

    let targets = [
        (KeyboardLayoutKind::Us, KeyboardSize::FullSize),
        (KeyboardLayoutKind::Jis, KeyboardSize::Minimum),
        (KeyboardLayoutKind::Us, KeyboardSize::Compact),
    ];

    let mut set_layout_fired = 0_u32;
    let mut t = 10_u64;
    for (kind, size) in targets {
        cfg.keyboard.layout = kind;
        cfg.keyboard.size = size;
        t += 20;
        let input = FrameInput {
            now_ms: t,
            dt_secs: 1.0 / 90.0,
            hmd_pose: Affine3A::IDENTITY,
            left: ControllerSample::default(),
            right: ControllerSample::default(),
            ..Default::default()
        };
        state.tick(&input, &cfg, &mut cmds);

        for cmd in &cmds {
            if let AppCommand::SetKeyboardLayout {
                kind: cmd_kind,
                size: cmd_size,
            } = *cmd
            {
                assert_eq!((cmd_kind, cmd_size), (kind, size));
                let spec = LayoutSpec::for_preset(cmd_kind, cmd_size);
                let expected_dims = match cmd_size {
                    KeyboardSize::Minimum => (1120, 424),
                    KeyboardSize::Compact => (1184, 424),
                    KeyboardSize::FullSize => (1464, 424),
                };
                assert_eq!(spec.dimensions(), expected_dims);
                let out = renderer.set_layout(cmd_kind, cmd_size, &palette, &mut fonts);
                assert_eq!((out.width, out.height), expected_dims);

                let uploaded = rgba_pm_to_bgra_region(
                    out.pixels_rgba_pm,
                    out.width,
                    out.height,
                    out.dirty,
                    &mut scratch,
                )
                .expect("full keyboard frame must fit scratch buffer");
                assert_eq!(uploaded, (0, 0, out.width, out.height, out.width * 4));

                let key_out = renderer
                    .redraw_key(0, KeyVisualState::Hovered, &palette, &mut fonts)
                    .expect("key 0 hover must produce dirty output");
                let sub = rgba_pm_to_bgra_region(
                    key_out.pixels_rgba_pm,
                    key_out.width,
                    key_out.height,
                    key_out.dirty,
                    &mut scratch,
                )
                .expect("dirty key sub-region must convert cleanly");
                assert_eq!(
                    (sub.0, sub.1, sub.2, sub.3),
                    (
                        key_out.dirty.x,
                        key_out.dirty.y,
                        key_out.dirty.width,
                        key_out.dirty.height
                    )
                );
                set_layout_fired += 1;
            }
        }
    }
    assert_eq!(set_layout_fired, 3);
}

#[test]
fn keyboard_resize_delayed_release_queue_retains_three_frames_and_clears_on_reset() {
    let mut queue = DelayedReleaseQueue::default();
    queue.push(10, "tex_compact");
    queue.push(11, "tex_fullsize");
    assert_eq!(queue.len(), 2);

    assert_eq!(queue.recycle(12), 0);
    assert_eq!(queue.len(), 2);
    assert_eq!(queue.recycle(13), 1);
    assert_eq!(queue.len(), 1);
    assert_eq!(queue.recycle(14), 1);
    assert_eq!(queue.len(), 0);

    // Device lost path drains immediately without waiting 3 frames.
    queue.push(20, "tex_minimum");
    assert_eq!(queue.len(), 1);
    assert_eq!(queue.drain_all(), 1);
    assert_eq!(queue.len(), 0);
}

#[test]
fn ui_bridge_needs_rebuild_and_release_textures_reset_keyboard_state() {
    let palette = ThemePalette::builtin("charcoal", &UiConfig::default()).expect("charcoal");
    let mut bridge =
        UiBridge::with_keyboard(palette, 0, KeyboardLayoutKind::Jis, KeyboardSize::FullSize);
    assert!(bridge.needs_rebuild());
    bridge.release_textures();
    assert!(bridge.needs_rebuild());
    assert_eq!(bridge.keyboard_tex_dims(), (0, 0));
    assert_eq!(bridge.delayed_keyboard_release_len(), 0);
}
