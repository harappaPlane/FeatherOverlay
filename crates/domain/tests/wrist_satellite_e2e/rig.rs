use crate::common::satellite_support::{
    aim_at_overlay_uv, satellite_size_meters, settle_satellite, track_world,
};
use crate::common::{
    ray_missing_all, single_monitor, wrist_cfg_zero_offset, wrist_frame, wrist_left_facing_hmd,
};
use domain::wrist::{SatelliteAnim, wrist_world_transform};
use domain::{
    AppCommand, AppConfig, AppState, CommandBuffer, ControllerSample, DeviceBattery, Hand,
    HapticKind, MAX_TRACKED_DEVICES, MediaTickState, OverlayId, WRIST_ASPECT_RATIO, WristToast,
    new_command_buffer,
};
use glam::{Affine3A, Vec2};

pub const SATELLITE_TARGETS: [OverlayId; 3] = [
    OverlayId::WristMedia,
    OverlayId::WristBattery,
    OverlayId::WristToast,
];

pub struct Rig {
    pub cfg: AppConfig,
    pub state: AppState,
    pub cmds: CommandBuffer,
    pub left: ControllerSample,
    pub now: u64,
    pub media: MediaTickState,
    pub batteries: [DeviceBattery; MAX_TRACKED_DEVICES],
}

impl Rig {
    pub fn new() -> Self {
        let mut cfg = wrist_cfg_zero_offset();
        cfg.input.grab_smoothing = 0.0;
        Self::with_cfg(cfg)
    }

    pub fn with_cfg(cfg: AppConfig) -> Self {
        Self {
            state: AppState::new(cfg, single_monitor()),
            cfg,
            cmds: new_command_buffer(),
            left: wrist_left_facing_hmd(),
            now: 100,
            media: MediaTickState::default(),
            batteries: [DeviceBattery::default(); MAX_TRACKED_DEVICES],
        }
    }

    pub fn with_toasts(toasts: usize) -> Self {
        let mut rig = Self::new();
        for _ in 0..toasts {
            rig.state.wrist.push_toast(WristToast::notice("toast"), 100);
        }
        rig
    }

    pub fn tick(&mut self, right: ControllerSample) {
        self.tick_dt(right, 1.0 / 90.0);
    }

    pub fn tick_dt(&mut self, right: ControllerSample, dt: f32) {
        self.now += 11;
        let mut input = wrist_frame(self.now, self.left, right);
        input.dt_secs = dt;
        input.media = self.media;
        input.batteries = self.batteries;
        self.state.tick(&input, &self.cfg, &mut self.cmds);
    }

    pub fn settle(&mut self, target: OverlayId) -> Affine3A {
        let mut world = None;
        settle_satellite(
            &mut self.state,
            &self.cfg,
            self.left,
            &mut self.now,
            &mut self.cmds,
            target,
            &mut world,
        );
        world.expect("satellite world")
    }

    pub fn settle_media(&mut self) -> Affine3A {
        self.state.wrist.media_open = true;
        self.settle(OverlayId::WristMedia)
    }

    pub fn settle_battery(&mut self) -> Affine3A {
        self.state.wrist.battery_open = true;
        self.settle(OverlayId::WristBattery)
    }

    pub fn settle_all(&mut self) -> [Affine3A; 3] {
        let mut worlds = [None; 3];
        for _ in 0..20 {
            self.tick(ray_missing_all());
            for (i, target) in SATELLITE_TARGETS.iter().enumerate() {
                track_world(&self.cmds, *target, self.left.pose, &mut worlds[i]);
            }
        }
        worlds.map(|w| w.expect("satellite world"))
    }

    pub fn aim(&self, world: Affine3A, target: OverlayId, uv: Vec2) -> ControllerSample {
        aim_at_overlay_uv(world, satellite_size_meters(target, &self.cfg), uv)
    }

    pub fn aim_media(&self, world: Affine3A, uv: Vec2) -> ControllerSample {
        self.aim(world, OverlayId::WristMedia, uv)
    }

    pub fn aim_battery(&self, world: Affine3A, uv: Vec2) -> ControllerSample {
        self.aim(world, OverlayId::WristBattery, uv)
    }

    pub fn aim_toast(&self, world: Affine3A, uv: Vec2) -> ControllerSample {
        self.aim(world, OverlayId::WristToast, uv)
    }

    pub fn wrist_aim(&self, uv: Vec2) -> ControllerSample {
        let world = wrist_world_transform(self.left.pose, &self.cfg.wrist);
        let w = self.cfg.wrist.width_meters;
        aim_at_overlay_uv(world, (w, w / WRIST_ASPECT_RATIO), uv)
    }
}

pub fn right_haptic(cmds: &[AppCommand], kind: HapticKind) -> bool {
    cmds.contains(&AppCommand::TriggerHaptic {
        hand: Hand::Right,
        kind,
    })
}

pub fn has_visible(cmds: &[AppCommand], target: OverlayId, visible: bool) -> bool {
    cmds.contains(&AppCommand::SetOverlayVisible { target, visible })
}

pub fn anim(
    progress: f32,
    target_open: bool,
    overlay_visible: bool,
    last_alpha_sent: f32,
) -> SatelliteAnim {
    SatelliteAnim {
        progress,
        target_open,
        overlay_visible,
        last_alpha_sent,
    }
}
