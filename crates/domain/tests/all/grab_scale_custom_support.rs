use crate::grab_scale_test_support::{
    approx, enter_desktop_scale, push_pose, setup_desktop, start_desktop_grab, tick_right,
};
use domain::{
    AppConfig, AppState, CommandBuffer, ControllerSample, MonitorLayout, new_command_buffer,
};
use glam::{Affine3A, Vec3};

pub fn custom_and_default_windows(
    cfg: AppConfig,
    layout: MonitorLayout,
) -> (AppConfig, AppState, CommandBuffer, u64, f32) {
    let (cfg, mut state, mut cmds, mut t) = setup_desktop(cfg, layout);
    let mut right = start_desktop_grab(&mut state, &cfg, &mut cmds, &mut t);
    enter_desktop_scale(&mut state, &cfg, &mut cmds, &mut t, &mut right);
    let start_pos = Vec3::from(right.pose.translation);
    let win_pose = state.window(0).expect("window 0").pose;
    let axis = (Vec3::from(win_pose.translation) - start_pos).normalize();
    push_pose(&mut right, start_pos, axis, 0.1);
    tick_right(&mut state, &cfg, &mut cmds, &mut t, right);
    let custom = state
        .window(0)
        .and_then(|w| w.custom_diagonal_meters)
        .expect("scaled window must be custom");
    let mut end = right;
    end.trigger_value = 0.0;
    end.grab_pressed = false;
    tick_right(&mut state, &cfg, &mut cmds, &mut t, end);
    let mut add = new_command_buffer();
    assert_eq!(
        state.add_window(Affine3A::IDENTITY, &mut add),
        Some(1),
        "second window must be created"
    );
    tick_right(
        &mut state,
        &cfg,
        &mut cmds,
        &mut t,
        ControllerSample::default(),
    );
    assert!(approx(
        state.window(0).unwrap().custom_diagonal_meters.unwrap(),
        custom,
        1e-6
    ));
    assert!(state.window(1).unwrap().custom_diagonal_meters.is_none());
    (cfg, state, cmds, t, custom)
}
