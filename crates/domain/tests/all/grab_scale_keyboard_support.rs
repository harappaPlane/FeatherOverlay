use crate::common::{aim_at_keyboard_key, ensure_window_zero, single_monitor};
use crate::grab_scale_test_support::{base_cfg, tick_right};
use domain::{
    AppConfig, AppState, CommandBuffer, ControllerSample, InteractionMode, KeyboardSize, OverlayId,
    new_command_buffer,
};
use glam::Vec3;

pub struct KeyboardScaleRig {
    pub cfg: AppConfig,
    pub state: AppState,
    pub cmds: CommandBuffer,
    pub t: u64,
    pub right: ControllerSample,
    pub start_pos: Vec3,
    pub axis: Vec3,
}

impl KeyboardScaleRig {
    pub fn setup(size: KeyboardSize, tweak: impl FnOnce(&mut AppConfig)) -> Self {
        let mut cfg = base_cfg();
        cfg.keyboard.size = size;
        tweak(&mut cfg);
        let mut state = AppState::new(cfg, single_monitor());
        let mut cmds = new_command_buffer();
        ensure_window_zero(&mut state, &mut cmds);
        let mut t = 0u64;
        tick_right(
            &mut state,
            &cfg,
            &mut cmds,
            &mut t,
            ControllerSample::default(),
        );
        let toggle = ControllerSample {
            valid: true,
            toggle_keyboard: true,
            ..Default::default()
        };
        tick_right(&mut state, &cfg, &mut cmds, &mut t, toggle);
        tick_right(
            &mut state,
            &cfg,
            &mut cmds,
            &mut t,
            ControllerSample::default(),
        );
        assert!(state.keyboard_visible, "keyboard must be visible");
        let mut right = aim_at_keyboard_key(&state, cfg.keyboard.layout, "a");
        right.grab_pressed = true;
        tick_right(&mut state, &cfg, &mut cmds, &mut t, right);
        assert!(
            matches!(
                state.mode,
                InteractionMode::Grabbing {
                    target: OverlayId::Keyboard,
                    scale: None,
                    ..
                }
            ),
            "mode={:?}",
            state.mode
        );
        right.trigger_value = 0.9;
        tick_right(&mut state, &cfg, &mut cmds, &mut t, right);
        assert!(
            matches!(
                state.mode,
                InteractionMode::Grabbing {
                    target: OverlayId::Keyboard,
                    scale: Some(_),
                    ..
                }
            ),
            "mode={:?}",
            state.mode
        );
        let start_pos = Vec3::from(right.pose.translation);
        let axis = (Vec3::from(state.keyboard_pose.translation) - start_pos).normalize();
        Self {
            cfg,
            state,
            cmds,
            t,
            right,
            start_pos,
            axis,
        }
    }

    pub fn tick(&mut self) {
        tick_right(
            &mut self.state,
            &self.cfg,
            &mut self.cmds,
            &mut self.t,
            self.right,
        );
    }

    pub fn push(&mut self, delta_m: f32) {
        self.right.pose.translation = (self.start_pos + self.axis * delta_m).into();
        self.tick();
    }
}
