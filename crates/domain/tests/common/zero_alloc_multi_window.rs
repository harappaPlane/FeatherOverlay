use domain::AppCommand::{
    AttachWindowMonitor, DetachWindow, SaveConfigAsync, SetOverlayAlpha, SetWindowFps,
};
use domain::{
    AppConfig, AppState, CommandBuffer, ControllerSample, DESKTOP_BAR_TEX_HEIGHT,
    DESKTOP_BAR_TEX_WIDTH, MAX_DESKTOP_WINDOWS, OPACITY_SLIDER_HIT_PX, OverlayId, WallClockKey,
    WristButtonAction, WristView,
};
use glam::{Affine3A, Vec2, Vec3};

use super::bar_sim::{bar_button_uv_for, bar_sample, fps_chip_uv};
use super::zero_alloc_radial::run_radial_scenario;
use super::zero_alloc_sim::{Fired, tick_at};
use super::{aim_at_wrist_button, ray_missing_all};

struct Runner<'a> {
    cfg: &'a AppConfig,
    state: &'a mut AppState,
    cmds: &'a mut CommandBuffer,
    left: ControllerSample,
    wrist_world: Affine3A,
    now_ms: &'a mut u64,
    ticks: usize,
}

impl Runner<'_> {
    fn step(&mut self, right: ControllerSample) {
        let clock = WallClockKey::new(1, 1, 0, 0, 0);
        tick_at(
            self.state,
            self.cfg,
            self.cmds,
            self.left,
            right,
            self.now_ms,
            clock,
            None,
        );
        self.ticks += 1;
    }

    fn tap_wrist(&mut self, action: WristButtonAction) {
        let mut c = aim_at_wrist_button(self.wrist_world, self.cfg, action, WristView::Home);
        c.trigger_value = 0.9;
        self.step(c);
        c.trigger_value = 0.0;
        self.step(c);
    }

    fn click_bar(&mut self, wid: u8, uv: Vec2) {
        for trig in [0.0_f32, 0.9, 0.0] {
            let s = bar_sample(self.state, wid, uv, trig);
            self.step(s);
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn run_multi_window_scenarios(
    cfg: &AppConfig,
    state: &mut AppState,
    cmds: &mut CommandBuffer,
    left: ControllerSample,
    wrist_world: Affine3A,
    now_ms: &mut u64,
    fired: &mut Fired,
) {
    let mut r = Runner {
        cfg,
        state,
        cmds,
        left,
        wrist_world,
        now_ms,
        ticks: 0,
    };

    // 1. Add windows up to MAX_DESKTOP_WINDOWS (8).
    while r.state.window_count() < MAX_DESKTOP_WINDOWS {
        r.tap_wrist(WristButtonAction::AddWindow);
        if r.cmds
            .iter()
            .any(|c| matches!(c, AttachWindowMonitor { .. }))
        {
            fired.win_added += 1;
        }
    }
    assert_eq!(r.state.window_count(), MAX_DESKTOP_WINDOWS);
    assert!(!r.state.can_add_window());

    // 2. 8-window batch hide & show (INITIAL_COMMAND_CAPACITY=224, 0 realloc).
    r.tap_wrist(WristButtonAction::ToggleDesktop);
    assert_eq!(r.state.visible_window_count(), 0);
    r.tap_wrist(WristButtonAction::ToggleDesktop);
    assert_eq!(r.state.visible_window_count(), MAX_DESKTOP_WINDOWS);
    fired.batch_toggle_8 += 1;

    // 3. GatherPicker: enter -> cancel -> enter -> confirm by click.
    r.tap_wrist(WristButtonAction::ResetPose);
    assert!(r.state.gather_active);
    fired.gather_entered += 1;
    r.tap_wrist(WristButtonAction::ResetPose);
    assert!(!r.state.gather_active);
    fired.gather_cancelled += 1;

    r.tap_wrist(WristButtonAction::ResetPose);
    assert!(r.state.gather_active);
    let win0_pose = r.state.window(0).expect("win 0").pose;
    let mut click0 = ControllerSample {
        valid: true,
        pose: Affine3A::from_translation(win0_pose.transform_point3(Vec3::Z)),
        trigger_value: 0.9,
        ..Default::default()
    };
    r.step(click0);
    assert!(!r.state.gather_active);
    fired.gather_confirmed += 1;
    click0.trigger_value = 0.0;
    r.step(click0);

    // 4. Popover on window 0: FPS 60 + opacity slider drag + release SaveConfigAsync.
    let settings_uv = bar_button_uv_for(domain::DesktopBarAction::ToggleSettings, 2);
    r.click_bar(0, settings_uv);
    assert!(r.state.is_settings_open(0));
    r.click_bar(0, fps_chip_uv(1));
    if r.cmds.contains(&SetWindowFps {
        window_id: 0,
        fps: 60,
    }) {
        fired.popover_fps += 1;
    }
    let (sx, sy, sw, sh) = OPACITY_SLIDER_HIT_PX;
    let sv = (sy as f32 + sh as f32 * 0.5) / DESKTOP_BAR_TEX_HEIGHT as f32;
    let su1 = (sx as f32 + sw as f32 * 0.3) / DESKTOP_BAR_TEX_WIDTH as f32;
    let su2 = (sx as f32 + sw as f32 * 0.7) / DESKTOP_BAR_TEX_WIDTH as f32;
    let s1 = bar_sample(r.state, 0, Vec2::new(su1, sv), 0.9);
    r.step(s1);
    if r.cmds.iter().any(|c| {
        matches!(
            c,
            SetOverlayAlpha {
                target: OverlayId::Desktop(0),
                ..
            }
        )
    }) {
        fired.popover_opacity += 1;
    }
    let s2 = bar_sample(r.state, 0, Vec2::new(su2, sv), 0.9);
    r.step(s2);
    let s3 = bar_sample(r.state, 0, Vec2::new(su2, sv), 0.0);
    r.step(s3);
    assert!(r.cmds.contains(&SaveConfigAsync));
    r.click_bar(0, settings_uv);

    // 5. Delete windows 7..1 down to window 0 only.
    let del_uv = bar_button_uv_for(domain::DesktopBarAction::DeleteWindow, 2);
    for wid in (1..MAX_DESKTOP_WINDOWS as u8).rev() {
        r.click_bar(wid, del_uv);
        if r.cmds.contains(&DetachWindow { window_id: wid }) {
            fired.win_deleted += 1;
        }
    }
    assert_eq!(r.state.window_count(), 1);
    run_radial_scenario(
        r.cfg,
        r.state,
        r.cmds,
        r.left,
        r.now_ms,
        fired,
        &mut r.ticks,
    );
    assert!(
        r.ticks <= 2_000,
        "pack5 phase exceeded 2000 ticks: {}",
        r.ticks
    );
    while r.ticks < 2_000 {
        r.step(ray_missing_all());
    }
}
