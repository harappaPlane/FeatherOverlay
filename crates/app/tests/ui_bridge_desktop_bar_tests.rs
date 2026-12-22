use app::UiBridge;
use domain::{
    AppConfig, AppState, DESKTOP_BAR_TEX_HEIGHT, DESKTOP_BAR_TEX_WIDTH, DesktopBarAction,
    MAX_DESKTOP_WINDOWS, MonitorLayout, MonitorRect, ThemePalette, UiConfig, new_command_buffer,
};
use glam::Affine3A;
use ui_renderer::{DesktopBarRenderSnapshot, DirtyRect};

fn two_monitors() -> MonitorLayout {
    MonitorLayout::from_monitors(&[
        MonitorRect {
            left: 0,
            top: 0,
            width: 1920,
            height: 1080,
            is_primary: true,
        },
        MonitorRect {
            left: 1920,
            top: 0,
            width: 2560,
            height: 1440,
            is_primary: false,
        },
    ])
}

#[test]
fn ui_bridge_renders_multiple_desktop_bars_and_syncs_theme_and_laser_palette() {
    let ui = UiConfig::default();
    let charcoal = ThemePalette::builtin("charcoal", &ui).expect("charcoal");
    let paper = ThemePalette::builtin("paper", &ui).expect("paper");
    let midnight = ThemePalette::builtin("midnight", &ui).expect("midnight");

    let mut bridge = UiBridge::new(charcoal, 0);
    assert_eq!(bridge.desktop_bar_texture_count(), 0);
    assert_eq!(bridge.active_palette().laser, charcoal.laser);

    let mut state = AppState::new(AppConfig::default(), two_monitors());
    let mut cmds = new_command_buffer();
    let w0 = state.add_window(Affine3A::IDENTITY, &mut cmds).unwrap();
    let w1 = state.add_window(Affine3A::IDENTITY, &mut cmds).unwrap();
    assert_eq!((w0, w1), (0, 1));

    let mut snap0 = DesktopBarRenderSnapshot::from_state(&state, 0).expect("snap 0");
    let snap1 = DesktopBarRenderSnapshot::from_state(&state, 1).expect("snap 1");
    assert!(DesktopBarRenderSnapshot::from_state(&state, 2).is_none());

    // Initial render for window 0 and window 1: full 640x480 DirtyRect each.
    let d0 = {
        let out = bridge.render_desktop_bar_output(0, &snap0).expect("bar 0");
        assert_eq!(
            (out.width, out.height),
            (DESKTOP_BAR_TEX_WIDTH, DESKTOP_BAR_TEX_HEIGHT)
        );
        out.dirty
    };
    let d1 = {
        let out = bridge.render_desktop_bar_output(1, &snap1).expect("bar 1");
        assert_eq!(
            (out.width, out.height),
            (DESKTOP_BAR_TEX_WIDTH, DESKTOP_BAR_TEX_HEIGHT)
        );
        out.dirty
    };
    assert_eq!(
        d0,
        DirtyRect::full(DESKTOP_BAR_TEX_WIDTH, DESKTOP_BAR_TEX_HEIGHT)
    );
    assert_eq!(
        d1,
        DirtyRect::full(DESKTOP_BAR_TEX_WIDTH, DESKTOP_BAR_TEX_HEIGHT)
    );

    // Out-of-range WindowId >= 8 safely returns None without panicking.
    for bad_id in [MAX_DESKTOP_WINDOWS as u8, 9, u8::MAX] {
        assert!(bridge.render_desktop_bar_output(bad_id, &snap0).is_none());
        assert!(!bridge.has_desktop_bar_texture(bad_id));
    }

    // Identical re-render is empty; button hover produces a partial DirtyRect.
    assert!(
        bridge
            .render_desktop_bar_output(0, &snap0)
            .unwrap()
            .dirty
            .is_empty()
    );
    snap0.hovered = Some(DesktopBarAction::ToggleLock);
    let hover_dirty = bridge.render_desktop_bar_output(0, &snap0).unwrap().dirty;
    assert!(!hover_dirty.is_empty());
    assert_ne!(
        hover_dirty,
        DirtyRect::full(DESKTOP_BAR_TEX_WIDTH, DESKTOP_BAR_TEX_HEIGHT)
    );

    // Theme change updates laser palette and invalidates all active desktop bar renderers.
    assert!(bridge.sync_theme(paper, 1));
    assert_eq!(bridge.active_palette().laser, paper.laser);
    bridge.invalidate_all_desktop_bars();
    assert_eq!(
        bridge.render_desktop_bar_output(0, &snap0).unwrap().dirty,
        DirtyRect::full(DESKTOP_BAR_TEX_WIDTH, DESKTOP_BAR_TEX_HEIGHT)
    );
    assert_eq!(
        bridge.render_desktop_bar_output(1, &snap1).unwrap().dirty,
        DirtyRect::full(DESKTOP_BAR_TEX_WIDTH, DESKTOP_BAR_TEX_HEIGHT)
    );

    // Switching to midnight updates laser color again and release invalidates target bar.
    assert!(bridge.sync_theme(midnight, 2));
    assert_eq!(bridge.active_palette().laser, midnight.laser);
    bridge.release_desktop_bar_texture(0);
    assert_eq!(
        bridge.render_desktop_bar_output(0, &snap0).unwrap().dirty,
        DirtyRect::full(DESKTOP_BAR_TEX_WIDTH, DESKTOP_BAR_TEX_HEIGHT)
    );
}
