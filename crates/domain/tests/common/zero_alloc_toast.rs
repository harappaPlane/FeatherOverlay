use domain::{
    AppCommand::{RedrawWristToast, SetOverlayVisible},
    AppConfig, AppState, CommandBuffer, ControllerSample, DeviceRole, OverlayId, WallClockKey,
    WristToast,
};

use super::ray_missing_all;
use super::zero_alloc_sim::{Fired, tick_at};

#[allow(clippy::too_many_arguments)]
pub(super) fn run_toast_lifecycle(
    cfg: &AppConfig,
    state: &mut AppState,
    cmds: &mut CommandBuffer,
    wrist_left: ControllerSample,
    now_ms: &mut u64,
    clock0: WallClockKey,
    fired: &mut Fired,
) {
    let toast = WristToast::low_battery(DeviceRole::Hmd, 15);
    tick_at(
        state,
        cfg,
        cmds,
        wrist_left,
        ray_missing_all(),
        now_ms,
        clock0,
        Some(toast),
    );
    assert_eq!(state.wrist.toast_list.len(), 1);
    assert_eq!(
        state.wrist.toast_list.entry_at(0).map(|e| e.toast),
        Some(toast)
    );
    fired.toast_shown += 1;

    let mut toast_redrew = cmds.contains(&RedrawWristToast);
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
        toast_redrew |= cmds.contains(&RedrawWristToast);
    }
    assert!(toast_redrew, "toast overlay never redrew");
    for _ in 0..60 {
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
        assert_eq!(state.wrist.toast_list.len(), 1);
    }

    assert!(state.wrist.toast_list.clear_all());
    state.wrist.toast_dirty = true;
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
    assert!(state.wrist.toast_list.is_empty());
    assert!(cmds.contains(&RedrawWristToast));
    fired.toast_cleared += 1;
    let mut toast_hidden = false;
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
        toast_hidden |= cmds.contains(&SetOverlayVisible {
            target: OverlayId::WristToast,
            visible: false,
        });
    }
    assert!(toast_hidden, "toast overlay never hid after clear_all");

    let pushed = WristToast::notice("pending toast");
    state.wrist.push_toast(pushed, *now_ms);
    assert_eq!(state.wrist.toast_list.len(), 1);
    assert!(state.wrist.toast_list.dismiss_visible_slot(0));
    state.wrist.toast_dirty = true;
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
    assert!(state.wrist.toast_list.is_empty());
    fired.toast_dismissed += 1;

    // Exercise Windows notification arrival, dedup update, and OS removal via tick.
    let win_toast = WristToast::windows(901);
    tick_at(
        state,
        cfg,
        cmds,
        wrist_left,
        ray_missing_all(),
        now_ms,
        clock0,
        Some(win_toast),
    );
    assert_eq!(state.wrist.toast_list.len(), 1);
    // Duplicate os_id via tick must bump in-place without allocating or duplicating.
    tick_at(
        state,
        cfg,
        cmds,
        wrist_left,
        ray_missing_all(),
        now_ms,
        clock0,
        Some(win_toast),
    );
    assert_eq!(state.wrist.toast_list.len(), 1);

    let win_toast2 = WristToast::windows(902);
    tick_at(
        state,
        cfg,
        cmds,
        wrist_left,
        ray_missing_all(),
        now_ms,
        clock0,
        Some(win_toast2),
    );
    assert_eq!(state.wrist.toast_list.len(), 2);

    let mut removal_input = domain::FrameInput {
        now_ms: *now_ms + 11,
        dt_secs: 1.0 / 90.0,
        left: wrist_left,
        right: ray_missing_all(),
        removed_os_toast_id: Some(901),
        ..Default::default()
    };
    *now_ms += 11;
    state.tick_with_clock(&removal_input, cfg, Some(clock0), cmds);
    assert_eq!(state.wrist.toast_list.len(), 1);

    // Clear remaining Windows notification through ClearAll button raycast/tick or list.
    let mut os_ids = [0_u32; domain::MAX_WRIST_TOASTS];
    let os_count = state.wrist.toast_list.clear_all_os_ids(&mut os_ids);
    assert_eq!(os_count, 1);
    assert_eq!(os_ids[0], 902);
    state.wrist.toast_dirty = true;
    removal_input.removed_os_toast_id = None;
    *now_ms += 11;
    removal_input.now_ms = *now_ms;
    state.tick_with_clock(&removal_input, cfg, Some(clock0), cmds);
    assert!(state.wrist.toast_list.is_empty());
}
