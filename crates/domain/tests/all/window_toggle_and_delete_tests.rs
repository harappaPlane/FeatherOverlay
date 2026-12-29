use crate::common;

use common::bar_sim::{bar_button_uv_for, click_bar};
use common::{
    dual_monitors, ray_missing_all, tap_wrist_button, wrist_cfg_zero_offset, wrist_frame,
    wrist_left_facing_hmd,
};
use domain::{
    AppCommand, AppState, DesktopBarAction, OverlayId, WristButtonAction, new_command_buffer,
};

#[test]
fn toggle_desktop_auto_adds_when_empty_batch_toggles_multiple_and_delete_cleans_up() {
    let cfg = wrist_cfg_zero_offset();
    let mut state = AppState::new(cfg, dual_monitors());
    let mut cmds = new_command_buffer();
    let left = wrist_left_facing_hmd();
    let mut t = 100_u64;
    state.tick(&wrist_frame(t, left, ray_missing_all()), &cfg, &mut cmds);

    // ToggleDesktop with 0 windows auto-adds 1 window.
    let first = tap_wrist_button(
        &mut state,
        &cfg,
        left,
        WristButtonAction::ToggleDesktop,
        &mut t,
        &mut cmds,
    );
    assert_eq!(state.window_count(), 1);
    assert!(state.is_desktop_visible());
    assert!(
        first
            .iter()
            .any(|c| matches!(c, AppCommand::AttachWindowMonitor { .. }))
    );

    // Add a 2nd window, open keyboard, then batch-hide via ToggleDesktop.
    tap_wrist_button(
        &mut state,
        &cfg,
        left,
        WristButtonAction::AddWindow,
        &mut t,
        &mut cmds,
    );
    assert_eq!(state.window_count(), 2);
    tap_wrist_button(
        &mut state,
        &cfg,
        left,
        WristButtonAction::ToggleKeyboard,
        &mut t,
        &mut cmds,
    );
    assert!(state.keyboard_visible);

    let hide = tap_wrist_button(
        &mut state,
        &cfg,
        left,
        WristButtonAction::ToggleDesktop,
        &mut t,
        &mut cmds,
    );
    assert!(!state.is_desktop_visible());
    assert_eq!(state.visible_window_count(), 0);
    assert_eq!(state.window_count(), 2);
    assert!(!state.keyboard_visible);
    assert!(hide.contains(&AppCommand::ReleaseAllInputs));

    // ToggleDesktop back ON restores both windows without adding a 3rd.
    let show = tap_wrist_button(
        &mut state,
        &cfg,
        left,
        WristButtonAction::ToggleDesktop,
        &mut t,
        &mut cmds,
    );
    assert_eq!(state.window_count(), 2);
    assert_eq!(state.visible_window_count(), 2);
    for wid in [0_u8, 1] {
        assert!(show.contains(&AppCommand::SetOverlayVisible {
            target: OverlayId::Desktop(wid),
            visible: true,
        }));
    }

    // Delete both windows via DesktopBar; deleting the last closes keyboard & clears visible.
    tap_wrist_button(
        &mut state,
        &cfg,
        left,
        WristButtonAction::ToggleKeyboard,
        &mut t,
        &mut cmds,
    );
    assert!(state.keyboard_visible);
    let del_uv = bar_button_uv_for(DesktopBarAction::DeleteWindow, 2);
    let d1 = click_bar(&mut state, &cfg, 1, del_uv, &mut t, &mut cmds);
    assert!(d1.contains(&AppCommand::DetachWindow { window_id: 1 }));
    assert_eq!(state.window_count(), 1);
    let d0 = click_bar(&mut state, &cfg, 0, del_uv, &mut t, &mut cmds);
    assert!(d0.contains(&AppCommand::DetachWindow { window_id: 0 }));
    assert_eq!(state.window_count(), 0);
    assert!(!state.is_desktop_visible());
    assert!(!state.keyboard_visible);
}
