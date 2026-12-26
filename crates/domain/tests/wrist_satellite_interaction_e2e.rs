mod common;

#[rustfmt::skip]
mod tests {
use crate::common::satellite_support::{aim_at_overlay_uv, satellite_size_meters, satellite_world_from_cmds, settle_satellite, track_world, uv_px};
use crate::common::{ray_missing_all, single_monitor, wrist_cfg_zero_offset, wrist_frame, wrist_left_facing_hmd};
use domain::wrist::wrist_world_transform;
use domain::{AppCommand, AppConfig, AppState, CommandBuffer, ControllerSample, Hand, HapticKind, InteractionMode, MediaControlCmd, MediaTickState, OverlayId, WRIST_ASPECT_RATIO, WristButtonAction, WristMediaHit, WristToast, WristToastHit, new_command_buffer};
use glam::{Affine3A, Vec2, Vec3};

struct Rig { cfg: AppConfig, state: AppState, cmds: CommandBuffer, left: ControllerSample, now: u64, media: MediaTickState }
impl Rig {
    fn new() -> Self {
        let mut cfg = wrist_cfg_zero_offset();
        cfg.input.grab_smoothing = 0.0;
        Self { state: AppState::new(cfg, single_monitor()), cfg, cmds: new_command_buffer(), left: wrist_left_facing_hmd(), now: 100, media: MediaTickState::default() }
    }
    fn tick(&mut self, right: ControllerSample) {
        self.now += 11;
        let mut input = wrist_frame(self.now, self.left, right);
        input.media = self.media;
        self.state.tick(&input, &self.cfg, &mut self.cmds);
    }
    fn settle(&mut self, target: OverlayId) -> Affine3A {
        let mut world = None;
        settle_satellite(&mut self.state, &self.cfg, self.left, &mut self.now, &mut self.cmds, target, &mut world);
        world.expect("satellite world")
    }
    fn settle_all(&mut self) -> [Affine3A; 3] {
        let targets = [OverlayId::WristMedia, OverlayId::WristBattery, OverlayId::WristToast];
        let mut worlds = [None; 3];
        for _ in 0..20 {
            self.tick(ray_missing_all());
            for (i, target) in targets.iter().enumerate() { track_world(&self.cmds, *target, self.left.pose, &mut worlds[i]); }
        }
        worlds.map(|w| w.expect("satellite world"))
    }
    fn aim(&self, world: Affine3A, target: OverlayId, uv: Vec2) -> ControllerSample { aim_at_overlay_uv(world, satellite_size_meters(target, &self.cfg), uv) }
    fn wrist_aim(&self, uv: Vec2) -> ControllerSample {
        let world = wrist_world_transform(self.left.pose, &self.cfg.wrist);
        let w = self.cfg.wrist.width_meters;
        aim_at_overlay_uv(world, (w, w / WRIST_ASPECT_RATIO), uv)
    }
}

#[test]
fn wrist_grab_moves_all_visible_satellites_and_skips_hidden_battery() {
    let mut rig = Rig::new();
    rig.state.wrist.media_open = true; rig.state.wrist.battery_open = true;
    rig.state.wrist.push_toast(WristToast::notice("grab"), 100);
    let [media_w, battery_w, toast_w] = rig.settle_all();
    let wrist_w = wrist_world_transform(rig.left.pose, &rig.cfg.wrist);
    let mut right = rig.wrist_aim(Vec2::new(0.5, 0.5)); right.grab_pressed = true;
    rig.tick(right);
    assert!(matches!(rig.state.mode, InteractionMode::Grabbing { hand: Hand::Right, target: OverlayId::Wrist, .. }));
    right.pose = Affine3A::from_translation(Vec3::new(0.18, 0.05, 0.02)) * right.pose;
    rig.tick(right);
    for (target, old) in [(OverlayId::Wrist, wrist_w), (OverlayId::WristMedia, media_w), (OverlayId::WristBattery, battery_w), (OverlayId::WristToast, toast_w)] {
        let new = satellite_world_from_cmds(&rig.cmds, target, rig.left.pose).expect("missing transform");
        assert!((Vec3::from(new.translation) - Vec3::from(old.translation)).length() > 1e-4, "stale transform {target:?}");
    }
    rig.state.wrist.battery_open = false;
    for _ in 0..20 { rig.tick(right); }
    assert!(!rig.state.wrist.battery_anim.overlay_visible);
    right.pose = Affine3A::from_translation(Vec3::new(-0.07, 0.04, 0.01)) * right.pose;
    rig.tick(right);
    for target in [OverlayId::Wrist, OverlayId::WristMedia, OverlayId::WristToast] {
        assert!(rig.cmds.iter().any(|c| matches!(*c, AppCommand::SetOverlayTransformTrackedDevice { target: t, .. } if t == target)), "missing {target:?}");
    }
    assert!(!rig.cmds.iter().any(|c| matches!(*c, AppCommand::SetOverlayTransformTrackedDevice { target: OverlayId::WristBattery, .. })));
}

#[test]
fn wrist_hidden_resets_satellites_and_clears_hover_press_and_accum() {
    let mut rig = Rig::new();
    rig.state.wrist.media_open = true; rig.state.wrist.battery_open = true;
    rig.state.wrist.push_toast(WristToast::notice("hide"), 100);
    let [media_w, _, _] = rig.settle_all();
    let mut right = rig.aim(media_w, OverlayId::WristMedia, uv_px(347.0, 44.0, 512.0, 116.0));
    right.trigger_value = 1.0;
    rig.tick(right);
    assert_eq!(rig.state.wrist.media_hovered, Some(WristMediaHit::Prev));
    assert_eq!(rig.state.wrist.media_pressed, Some(WristMediaHit::Prev));
    rig.state.wrist.toast_hovered = Some(WristToastHit::DismissSlot(0)); rig.state.wrist.toast_pressed = Some(WristToastHit::DismissSlot(0));
    rig.state.wrist.hovered_btn = Some(WristButtonAction::ToggleQuickSettings); rig.state.wrist.pressed_btn = Some(WristButtonAction::ToggleQuickSettings);
    rig.state.wrist.battery_scroll_accum = 0.4; rig.state.wrist.toast_scroll_accum = 0.6;
    rig.left.valid = false;
    rig.tick(ray_missing_all());
    for target in [OverlayId::WristMedia, OverlayId::WristBattery, OverlayId::WristToast] {
        assert!(rig.cmds.contains(&AppCommand::SetOverlayVisible { target, visible: false }));
    }
    let w = &rig.state.wrist;
    assert_eq!((&w.media_hovered, &w.media_pressed, &w.toast_hovered, &w.toast_pressed), (&None, &None, &None, &None));
    assert_eq!((&w.hovered_btn, &w.pressed_btn, &w.hovered_surface), (&None, &None, &None));
    assert!(w.media_dirty && w.toast_dirty);
    assert_eq!((w.battery_scroll_accum, w.toast_scroll_accum), (0.0, 0.0));
}

#[test]
fn closing_media_only_clears_hover_when_hide_completes() {
    let mut rig = Rig::new();
    rig.state.wrist.media_open = true;
    let media_w = rig.settle(OverlayId::WristMedia);
    let mut right = rig.aim(media_w, OverlayId::WristMedia, uv_px(347.0, 44.0, 512.0, 116.0)); right.trigger_value = 1.0;
    rig.tick(right);
    assert_eq!(rig.state.wrist.media_hovered, Some(WristMediaHit::Prev));
    assert_eq!(rig.state.wrist.media_pressed, Some(WristMediaHit::Prev));
    rig.state.wrist.media_open = false;
    let mut guard = 0;
    while rig.state.wrist.media_anim.progress > 0.08 { rig.tick(ray_missing_all()); guard += 1; assert!(guard < 20); }
    assert!(rig.state.wrist.media_anim.overlay_visible && rig.state.wrist.visible);
    rig.state.wrist.media_hovered = Some(WristMediaHit::Prev); rig.state.wrist.media_pressed = Some(WristMediaHit::Prev); rig.state.wrist.media_dirty = false;
    rig.tick(ray_missing_all());
    assert!(rig.cmds.contains(&AppCommand::SetOverlayVisible { target: OverlayId::WristMedia, visible: false }));
    assert_eq!((rig.state.wrist.media_hovered, rig.state.wrist.media_pressed), (None, None));
    assert!(rig.state.wrist.media_dirty);
}

#[test]
fn cross_surface_hover_clears_media_and_toast_with_redraw() {
    let mut rig = Rig::new();
    rig.state.wrist.media_open = true; rig.state.wrist.battery_open = true;
    rig.state.wrist.push_toast(WristToast::notice("cross"), 100);
    let [media_w, _, toast_w] = rig.settle_all();
    rig.tick(rig.aim(media_w, OverlayId::WristMedia, uv_px(347.0, 44.0, 512.0, 116.0)));
    assert_eq!(rig.state.wrist.media_hovered, Some(WristMediaHit::Prev));
    rig.tick(rig.wrist_aim(Vec2::new(0.5, 0.5)));
    assert_eq!((rig.state.wrist.media_hovered, rig.state.wrist.media_pressed), (None, None));
    assert!(rig.cmds.contains(&AppCommand::RedrawWristMedia));
    rig.tick(rig.aim(toast_w, OverlayId::WristToast, uv_px(382.0, 78.0, 424.0, 468.0)));
    assert_eq!(rig.state.wrist.toast_hovered, Some(WristToastHit::DismissSlot(0)));
    rig.tick(rig.wrist_aim(Vec2::new(0.5, 0.5)));
    assert_eq!((rig.state.wrist.toast_hovered, rig.state.wrist.toast_pressed), (None, None));
    assert!(rig.cmds.contains(&AppCommand::RedrawWristToast));
}

#[test]
fn media_matching_seekbar_and_nonfinite_guards() {
    let mut rig = Rig::new();
    rig.state.wrist.media_open = true;
    let media_w = rig.settle(OverlayId::WristMedia);
    rig.media = MediaTickState { generation: 1, has_session: true, is_playing: true, can_seek: true, position_secs: 10, duration_secs: 120 };
    rig.tick(ray_missing_all());
    let prev = uv_px(347.0, 44.0, 512.0, 116.0);
    let next = uv_px(471.0, 44.0, 512.0, 116.0);
    let mut right = rig.aim(media_w, OverlayId::WristMedia, prev); right.trigger_value = 1.0;
    rig.tick(right);
    assert_eq!(rig.state.wrist.media_pressed, Some(WristMediaHit::Prev));
    let mut moved = rig.aim(media_w, OverlayId::WristMedia, next); moved.trigger_value = rig.cfg.input.trigger_release_threshold;
    rig.tick(moved);
    assert_eq!(rig.state.wrist.media_pressed, None);
    assert!(!rig.cmds.iter().any(|c| matches!(*c, AppCommand::MediaControl(_))));
    let mut press = rig.aim(media_w, OverlayId::WristMedia, uv_px(115.6, 98.0, 512.0, 116.0)); press.trigger_value = 1.0;
    rig.tick(press);
    assert!(matches!(rig.state.wrist.media_pressed, Some(WristMediaHit::SeekBar(_))));
    let mut drag = rig.aim(media_w, OverlayId::WristMedia, uv_px(396.4, 98.0, 512.0, 116.0)); drag.trigger_value = 1.0;
    rig.tick(drag);
    drag.trigger_value = rig.cfg.input.trigger_release_threshold;
    rig.tick(drag);
    let ratio = rig.cmds.iter().find_map(|c| match *c { AppCommand::MediaControl(MediaControlCmd::SeekRatio(r)) => Some(r), _ => None }).expect("SeekRatio command");
    assert!((ratio - 0.8).abs() < 0.05, "ratio={ratio}");
    let mut hold = rig.aim(media_w, OverlayId::WristMedia, prev); hold.trigger_value = 1.0;
    rig.tick(hold);
    assert_eq!(rig.state.wrist.media_pressed, Some(WristMediaHit::Prev));
    let mut nan = hold; nan.trigger_value = f32::NAN;
    rig.tick(nan);
    assert_eq!(rig.state.wrist.media_pressed, None);
    assert!(!rig.cmds.iter().any(|c| matches!(*c, AppCommand::MediaControl(_))));
    let empty = rig.aim(media_w, OverlayId::WristMedia, uv_px(120.0, 40.0, 512.0, 116.0));
    for _ in 0..2 {
        rig.tick(empty);
        assert!(!rig.cmds.iter().any(|c| matches!(*c, AppCommand::TriggerHaptic { kind: HapticKind::HoverTick, .. })));
    }
}

#[test]
fn hidden_satellite_dirty_flags_do_not_emit_redraws() {
    let mut rig = Rig::new();
    rig.tick(ray_missing_all());
    let w = &rig.state.wrist;
    assert!(w.visible && !w.media_anim.overlay_visible && !w.battery_anim.overlay_visible && !w.toast_anim.overlay_visible);
    rig.state.wrist.media_dirty = true; rig.state.wrist.battery_dirty = true; rig.state.wrist.toast_dirty = true;
    rig.tick(ray_missing_all());
    for cmd in [AppCommand::RedrawWristMedia, AppCommand::RedrawWristBattery, AppCommand::RedrawWristToast] {
        assert!(!rig.cmds.contains(&cmd), "unexpected {cmd:?}");
    }
}
}
