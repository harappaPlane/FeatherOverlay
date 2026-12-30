use domain::{
    AppCommand::{RedrawWristBattery, RedrawWristMedia, SetOverlayVisible},
    AppConfig, AppState, CommandBuffer, ControllerSample, OverlayId, WallClockKey,
    WristButtonAction, WristView,
};

use super::ray_missing_all;
use super::zero_alloc_sim::{Fired, tick_at};
use super::zero_alloc_wrist::{TapRig, tap_at};

#[allow(clippy::too_many_arguments)]
pub(super) fn run_battery_and_media(
    cfg: &AppConfig,
    state: &mut AppState,
    cmds: &mut CommandBuffer,
    wrist_left: ControllerSample,
    wrist_world: glam::Affine3A,
    now_ms: &mut u64,
    clock0: WallClockKey,
    fired: &mut Fired,
) {
    let rig = TapRig {
        wrist_left,
        wrist_world,
        clock: clock0,
    };
    // Battery satellite: toggle open, settle animation, then toggle closed.
    tap_at(
        state,
        cfg,
        cmds,
        &rig,
        (WristButtonAction::ToggleBatteryDetail, WristView::Home),
        now_ms,
    );
    assert!(state.wrist.battery_open);
    fired.battery_opened += 1;
    let (mut shown, mut redrew) = (false, false);
    for _ in 0..20 {
        tick_at(
            state,
            cfg,
            cmds,
            wrist_left,
            ray_missing_all(),
            now_ms,
            clock0,
            None,
        );
        assert!(state.wrist.battery_open);
        shown |= cmds.contains(&SetOverlayVisible {
            target: OverlayId::WristBattery,
            visible: true,
        });
        redrew |= cmds.contains(&RedrawWristBattery);
    }
    assert!(shown && redrew, "battery satellite failed to show/redraw");
    tap_at(
        state,
        cfg,
        cmds,
        &rig,
        (WristButtonAction::ToggleBatteryDetail, WristView::Home),
        now_ms,
    );
    assert!(!state.wrist.battery_open);
    fired.battery_closed += 1;
    let mut hidden = false;
    for _ in 0..20 {
        tick_at(
            state,
            cfg,
            cmds,
            wrist_left,
            ray_missing_all(),
            now_ms,
            clock0,
            None,
        );
        hidden |= cmds.contains(&SetOverlayVisible {
            target: OverlayId::WristBattery,
            visible: false,
        });
    }
    assert!(hidden, "battery satellite never hid after close animation");

    // Media satellite toggle ON persists config and shows the capsule.
    assert!(tap_at(
        state,
        cfg,
        cmds,
        &rig,
        (WristButtonAction::ToggleMediaPlayer, WristView::Home),
        now_ms,
    ));
    assert!(state.config.wrist.media_player_visible && state.wrist.media_open);
    fired.media_toggled += 1;
    let (mut media_shown, mut media_redrew) = (false, false);
    for _ in 0..20 {
        tick_at(
            state,
            cfg,
            cmds,
            wrist_left,
            ray_missing_all(),
            now_ms,
            clock0,
            None,
        );
        media_shown |= cmds.contains(&SetOverlayVisible {
            target: OverlayId::WristMedia,
            visible: true,
        });
        media_redrew |= cmds.contains(&RedrawWristMedia);
    }
    assert!(
        media_shown && media_redrew,
        "media satellite failed to show/redraw"
    );
    assert!(tap_at(
        state,
        cfg,
        cmds,
        &rig,
        (WristButtonAction::ToggleMediaPlayer, WristView::Home),
        now_ms,
    ));
    assert!(!state.config.wrist.media_player_visible && !state.wrist.media_open);
    fired.media_closed += 1;
    let mut media_hidden = false;
    for _ in 0..20 {
        tick_at(
            state,
            cfg,
            cmds,
            wrist_left,
            ray_missing_all(),
            now_ms,
            clock0,
            None,
        );
        media_hidden |= cmds.contains(&SetOverlayVisible {
            target: OverlayId::WristMedia,
            visible: false,
        });
    }
    assert!(
        media_hidden,
        "media satellite never hid after close animation"
    );
}
