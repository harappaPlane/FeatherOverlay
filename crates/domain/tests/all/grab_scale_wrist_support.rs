use crate::common::{
    aim_at_wrist_uv, ensure_window_zero, ray_missing_all, single_monitor, wrist_frame,
    wrist_left_facing_hmd,
};
use crate::grab_scale_test_support::{STEP_MS, wrist_scale_cfg};
use domain::wrist::wrist_world_transform;
use domain::{
    AppConfig, AppState, CommandBuffer, ControllerSample, InteractionMode, OverlayId, WristToast,
    new_command_buffer,
};
use glam::{Affine3A, Vec2, Vec3};

pub struct WristScaleRig {
    pub cfg: AppConfig,
    pub state: AppState,
    pub cmds: CommandBuffer,
    pub left: ControllerSample,
    pub right: ControllerSample,
    pub t: u64,
    pub axis_local: Vec3,
    pub start_ctrl_local: Vec3,
    pub start_width: f32,
}

impl WristScaleRig {
    pub fn setup(open_satellites: bool) -> Self {
        let cfg = wrist_scale_cfg();
        let mut state = AppState::new(cfg, single_monitor());
        let mut cmds = new_command_buffer();
        ensure_window_zero(&mut state, &mut cmds);
        let left = wrist_left_facing_hmd();
        let mut t = 100u64;
        state.tick(&wrist_frame(t, left, ray_missing_all()), &cfg, &mut cmds);
        assert!(state.wrist.visible, "wrist must be visible");
        if open_satellites {
            state.wrist.media_open = true;
            state.wrist.battery_open = true;
            state.wrist.push_toast(WristToast::notice("scale"), t);
            for _ in 0..20 {
                t += STEP_MS;
                state.tick(&wrist_frame(t, left, ray_missing_all()), &cfg, &mut cmds);
            }
            assert!(state.wrist.media_anim.overlay_visible);
            assert!(state.wrist.battery_anim.overlay_visible);
            assert!(state.wrist.toast_anim.overlay_visible);
        }
        let world = wrist_world_transform(left.pose, &cfg.wrist);
        let mut right = aim_at_wrist_uv(world, &cfg, Vec2::new(0.5, 0.5));
        right.grab_pressed = true;
        t += STEP_MS;
        state.tick(&wrist_frame(t, left, right), &cfg, &mut cmds);
        assert!(
            matches!(
                state.mode,
                InteractionMode::Grabbing {
                    target: OverlayId::Wrist,
                    scale: None,
                    ..
                }
            ),
            "mode={:?}",
            state.mode
        );
        right.trigger_value = 0.9;
        t += STEP_MS;
        state.tick(&wrist_frame(t, left, right), &cfg, &mut cmds);
        assert!(
            matches!(
                state.mode,
                InteractionMode::Grabbing {
                    target: OverlayId::Wrist,
                    scale: Some(_),
                    ..
                }
            ),
            "mode={:?}",
            state.mode
        );
        let anchor = left.wrist_anchor_pose();
        let start_ctrl_local = anchor
            .inverse()
            .transform_point3(Vec3::from(right.pose.translation));
        let overlay_local = Vec3::new(cfg.wrist.offset_x, cfg.wrist.offset_y, cfg.wrist.offset_z);
        let axis_local = (overlay_local - start_ctrl_local).normalize();
        let start_width = cfg.wrist.width_meters;
        Self {
            cfg,
            state,
            cmds,
            left,
            right,
            t,
            axis_local,
            start_ctrl_local,
            start_width,
        }
    }

    pub fn tick(&mut self) {
        self.t += STEP_MS;
        let input = wrist_frame(self.t, self.left, self.right);
        self.state.tick(&input, &self.cfg, &mut self.cmds);
    }

    pub fn apply_world(&mut self, transform: Affine3A) {
        self.left.pose = transform * self.left.pose;
        self.right.pose = transform * self.right.pose;
        if let Some(raw) = self.left.raw_pose {
            self.left.raw_pose = Some(transform * raw);
        }
        if let Some(raw) = self.right.raw_pose {
            self.right.raw_pose = Some(transform * raw);
        }
        self.tick();
    }

    pub fn push_local(&mut self, delta_m: f32) {
        let target_local = self.start_ctrl_local + self.axis_local * delta_m;
        let world = self.left.pose.transform_point3(target_local);
        self.right.pose.translation = world.into();
        self.tick();
    }
}
