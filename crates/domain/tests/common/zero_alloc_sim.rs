use domain::{
    AppConfig, AppState, CommandBuffer, ControllerSample, FrameInput, WallClockKey, WristToast,
};

use super::zero_alloc_base::run_base;
use super::zero_alloc_grab_scale::run_grab_scale_scenarios;
use super::zero_alloc_multi_window::run_multi_window_scenarios;
use super::zero_alloc_settings::run_settings_scenarios;
use super::zero_alloc_wrist::run_wrist_scenarios;

#[derive(Default, Debug)]
pub struct Fired {
    pub base: [usize; 16],
    pub battery_opened: usize,
    pub battery_closed: usize,
    pub media_toggled: usize,
    pub media_closed: usize,
    pub toast_shown: usize,
    pub toast_cleared: usize,
    pub toast_dismissed: usize,
    pub cycle_theme: usize,
    pub reduce_transparency: usize,
    pub cycle_keyboard_size: usize,
    pub toggle_language: usize,
    pub clock_minute: usize,
    pub win_added: usize,
    pub win_deleted: usize,
    pub batch_toggle_8: usize,
    pub gather_entered: usize,
    pub gather_cancelled: usize,
    pub gather_confirmed: usize,
    pub popover_fps: usize,
    pub popover_opacity: usize,
    pub radial_opened: usize,
    pub radial_sector_changed: usize,
    pub radial_confirmed: usize,
    pub grab_scale_desktop: usize,
    pub grab_scale_keyboard: usize,
    pub grab_scale_wrist: usize,
    pub settings_opened: usize,
    pub settings_closed: usize,
    pub settings_hovered: usize,
    pub settings_category_switched: usize,
    pub settings_slider_dragged: usize,
    pub settings_toggled: usize,
    pub settings_theme_selected: usize,
}

impl Fired {
    #[must_use]
    pub fn all_positive(&self) -> bool {
        self.base.iter().all(|&n| n > 0)
            && self.battery_opened > 0
            && self.battery_closed > 0
            && self.media_toggled > 0
            && self.media_closed > 0
            && self.toast_shown > 0
            && self.toast_cleared > 0
            && self.toast_dismissed > 0
            && self.cycle_theme > 0
            && self.reduce_transparency > 0
            && self.cycle_keyboard_size > 0
            && self.toggle_language > 0
            && self.clock_minute > 0
            && self.win_added >= 7
            && self.win_deleted >= 7
            && self.batch_toggle_8 > 0
            && self.gather_entered > 0
            && self.gather_cancelled > 0
            && self.gather_confirmed > 0
            && self.popover_fps > 0
            && self.popover_opacity > 0
            && self.radial_opened > 0
            && self.radial_sector_changed > 0
            && self.radial_confirmed > 0
            && self.grab_scale_desktop > 0
            && self.grab_scale_keyboard > 0
            && self.grab_scale_wrist > 0
            && self.settings_opened > 0
            && self.settings_closed > 0
            && self.settings_hovered > 0
            && self.settings_category_switched > 0
            && self.settings_slider_dragged > 0
            && self.settings_toggled > 0
            && self.settings_theme_selected > 0
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn tick_at(
    state: &mut AppState,
    cfg: &AppConfig,
    cmds: &mut CommandBuffer,
    left: ControllerSample,
    right: ControllerSample,
    now_ms: &mut u64,
    clock: WallClockKey,
    incoming_toast: Option<WristToast>,
) {
    *now_ms += 11;
    let input = FrameInput {
        now_ms: *now_ms,
        dt_secs: 1.0 / 90.0,
        left,
        right,
        incoming_toast,
        ..Default::default()
    };
    state.tick_with_clock(&input, cfg, Some(clock), cmds);
}

pub fn run_simulation(
    cfg: &AppConfig,
    state: &mut AppState,
    cmds: &mut CommandBuffer,
    wrist_left: ControllerSample,
    wrist_world: glam::Affine3A,
) -> Fired {
    let mut fired = Fired::default();
    let mut now_ms = 0_u64;
    run_base(
        cfg,
        state,
        cmds,
        wrist_left,
        wrist_world,
        &mut now_ms,
        &mut fired,
    );
    run_multi_window_scenarios(
        cfg,
        state,
        cmds,
        wrist_left,
        wrist_world,
        &mut now_ms,
        &mut fired,
    );
    run_grab_scale_scenarios(cfg, state, cmds, wrist_left, &mut now_ms, &mut fired);
    run_wrist_scenarios(
        cfg,
        state,
        cmds,
        wrist_left,
        wrist_world,
        &mut now_ms,
        &mut fired,
    );
    run_settings_scenarios(
        cfg,
        state,
        cmds,
        wrist_left,
        wrist_world,
        &mut now_ms,
        &mut fired,
    );
    let clock = WallClockKey::new(1, 1, 0, 0, 1);
    while now_ms < 110_000 {
        tick_at(
            state,
            cfg,
            cmds,
            wrist_left,
            super::ray_missing_all(),
            &mut now_ms,
            clock,
            None,
        );
    }
    assert_eq!(now_ms, 110_000);
    fired
}
