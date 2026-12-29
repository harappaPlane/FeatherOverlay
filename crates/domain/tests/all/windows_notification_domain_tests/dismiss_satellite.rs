use crate::common::satellite_support::{
    aim_at_overlay_uv, satellite_size_meters, settle_satellite, uv_px,
};
use crate::common::{single_monitor, wrist_cfg_zero_offset, wrist_frame, wrist_left_facing_hmd};
use domain::{
    AppCommand, AppConfig, AppState, CommandBuffer, ControllerSample, DeviceRole, OverlayId,
    WristToast, new_command_buffer,
};
use glam::Affine3A;

const DISMISS_SLOT_0_PX: (f32, f32) = (382.0, 78.0);
const CLEAR_ALL_PX: (f32, f32) = (346.0, 22.0);

struct ToastRig {
    cfg: AppConfig,
    state: AppState,
    cmds: CommandBuffer,
    left: ControllerSample,
    now: u64,
    world: Affine3A,
}

impl ToastRig {
    fn new(toasts: &[WristToast]) -> Self {
        let cfg = wrist_cfg_zero_offset();
        let mut state = AppState::new(cfg, single_monitor());
        for toast in toasts {
            state.wrist.push_toast(*toast, 100);
        }
        let left = wrist_left_facing_hmd();
        let mut cmds = new_command_buffer();
        let mut now = 100_u64;
        let mut world = None;
        settle_satellite(
            &mut state,
            &cfg,
            left,
            &mut now,
            &mut cmds,
            OverlayId::WristToast,
            &mut world,
        );
        Self {
            cfg,
            state,
            cmds,
            left,
            now,
            world: world.expect("toast satellite world"),
        }
    }

    fn click(&mut self, px: (f32, f32)) {
        let size = satellite_size_meters(OverlayId::WristToast, &self.cfg);
        let uv = uv_px(px.0, px.1, 424.0, 468.0);
        let mut right = aim_at_overlay_uv(self.world, size, uv);
        right.trigger_value = 1.0;
        self.now += 11;
        self.state.tick(
            &wrist_frame(self.now, self.left, right),
            &self.cfg,
            &mut self.cmds,
        );
        right.trigger_value = self.cfg.input.trigger_release_threshold;
        self.now += 11;
        self.state.tick(
            &wrist_frame(self.now, self.left, right),
            &self.cfg,
            &mut self.cmds,
        );
    }
}

#[test]
fn dismiss_slot_click_on_windows_toast_emits_dismiss_os_notification() {
    let mut rig = ToastRig::new(&[WristToast::windows(77)]);
    rig.click(DISMISS_SLOT_0_PX);
    assert!(rig.state.wrist.toast_list.is_empty());
    let ids: Vec<_> = rig
        .cmds
        .iter()
        .filter_map(|cmd| match *cmd {
            AppCommand::DismissOsNotification { os_id } => Some(os_id),
            _ => None,
        })
        .collect();
    assert_eq!(ids, [77]);
    assert!(
        rig.cmds
            .contains(&AppCommand::DismissOsNotification { os_id: 77 })
    );
}

#[test]
fn dismiss_slot_click_on_low_battery_toast_removes_without_os_dismiss_command() {
    let mut rig = ToastRig::new(&[WristToast::low_battery(DeviceRole::Hmd, 15)]);
    rig.click(DISMISS_SLOT_0_PX);
    assert!(rig.state.wrist.toast_list.is_empty());
    assert!(
        !rig.cmds
            .iter()
            .any(|cmd| matches!(cmd, AppCommand::DismissOsNotification { .. }))
    );
}

#[test]
fn clear_all_click_emits_dismiss_only_for_windows_ids_in_mixed_stack() {
    let mut rig = ToastRig::new(&[
        WristToast::windows(11),
        WristToast::low_battery(DeviceRole::Hmd, 15),
        WristToast::windows(22),
        WristToast::notice("info"),
    ]);
    rig.click(CLEAR_ALL_PX);
    assert!(rig.state.wrist.toast_list.is_empty());
    let mut ids: Vec<_> = rig
        .cmds
        .iter()
        .filter_map(|cmd| match *cmd {
            AppCommand::DismissOsNotification { os_id } => Some(os_id),
            _ => None,
        })
        .collect();
    ids.sort_unstable();
    assert_eq!(ids, [11, 22]);
}
