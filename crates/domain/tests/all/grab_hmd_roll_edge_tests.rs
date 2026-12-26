use crate::common;
#[rustfmt::skip]
mod grab_hmd_roll_edge {
use super::common::{aim_at_keyboard_key, single_monitor};
use domain::keyboard_layout::KeyboardLayout;
use domain::math::{facing_hmd_rotation, facing_hmd_rotation_with_up, hmd_up_vector, keyboard_relative_pose_for_aspect};
use domain::{AppConfig, AppState, CommandBuffer, ControllerSample, DesktopWindowState, FrameInput, InteractionMode, KeyboardLayoutKind, OverlayId, desktop_bar_relative_pose, new_command_buffer};
use glam::{Affine3A, Mat3, Quat, Vec3};
const DT: f32 = 1.0 / 90.0;
const MS: u64 = 11;
const HALF_PI: f32 = std::f32::consts::FRAC_PI_2;
const PI: f32 = std::f32::consts::PI;
fn ctrl(pose: Affine3A) -> ControllerSample { ControllerSample { valid: true, pose, ..Default::default() } }
fn hmd(pos: Vec3) -> Affine3A { Affine3A::from_translation(pos) }
fn rot_pose(q: Quat, pos: Vec3) -> Affine3A { Affine3A::from_rotation_translation(q, pos) }
fn frame(now_ms: u64, hmd_pose: Affine3A, right: ControllerSample) -> FrameInput { FrameInput { now_ms, dt_secs: DT, hmd_pose, right, ..Default::default() } }
fn cfg(grab_smoothing: f32) -> AppConfig { let mut c = AppConfig::default(); c.wrist.enabled = false; c.input.pointer_smoothing = 0.0; c.input.grab_smoothing = grab_smoothing; c }
fn rot(pose: Affine3A) -> Quat { Quat::from_affine3(&pose).normalize() }
fn ang(a: Quat, b: Quat) -> f32 { 2.0 * a.normalize().dot(b.normalize()).abs().clamp(0.0, 1.0).acos() }
fn unit(q: Quat) -> bool { q.is_finite() && (q.length() - 1.0).abs() < 1e-4 }
fn faces(q: Quat, pos: Vec3, hpos: Vec3, min_dot: f32) -> bool { (q * Vec3::Z).dot((hpos - pos).normalize()) > min_dot }
fn vclose(a: Vec3, b: Vec3, tol: f32) -> bool { (a - b).length() <= tol }
fn proj_up(up: Vec3, pos: Vec3, hpos: Vec3) -> Vec3 { let z = (hpos - pos).normalize(); (up - z * up.dot(z)).normalize() }
fn close(a: Affine3A, b: Affine3A, tol: f32) { for (i, (x, y)) in a.to_cols_array().iter().zip(b.to_cols_array()).enumerate() { assert!((x - y).abs() <= tol, "col[{i}]: {x} vs {y}"); } }
fn grabbing(state: &AppState, target: OverlayId) -> bool { matches!(state.mode, InteractionMode::Grabbing { target: t, .. } if t == target) }
fn grab_parts(state: &AppState) -> (Vec3, f32) {
    match state.mode { InteractionMode::Grabbing { local_dir, current_dist, .. } => (local_dir, current_dist), _ => panic!("not grabbing") }
}
fn expected_kb(cfg: &AppConfig, w: DesktopWindowState) -> Affine3A { let spec = KeyboardLayout::for_preset(cfg.keyboard.layout, cfg.keyboard.size).spec(); keyboard_relative_pose_for_aspect(w.pose, w.size.1, spec.effective_width_meters(cfg.keyboard.width_meters), spec.aspect_ratio(), cfg.keyboard.tilt_degrees) }
struct H { cfg: AppConfig, st: AppState, cmds: CommandBuffer, hp: Vec3, t: u64 }
impl H {
    fn new(cfg: AppConfig, hp: Vec3) -> Self {
        let mut st = AppState::new(cfg, single_monitor()); let mut cmds = new_command_buffer();
        st.add_window(hmd(hp), &mut cmds).expect("window 0"); st.tick(&frame(0, hmd(hp), ControllerSample::default()), &cfg, &mut cmds); Self { cfg, st, cmds, hp, t: MS }
    }
    fn tick_hmd(&mut self, pose: Affine3A, right: ControllerSample, n: usize) { for _ in 0..n { self.t += MS; self.st.tick(&frame(self.t, pose, right), &self.cfg, &mut self.cmds); } }
    fn tick(&mut self, right: ControllerSample, n: usize) { self.tick_hmd(hmd(self.hp), right, n); }
    fn show_keyboard(&mut self) { let show = ControllerSample { valid: true, toggle_keyboard: true, ..Default::default() }; self.tick(show, 1); self.tick(ControllerSample::default(), 1); assert!(self.st.keyboard_visible); }
    fn win(&self) -> DesktopWindowState { *self.st.window(0).expect("window 0") }
    fn aim(&self) -> ControllerSample { let p = self.win().pose; let (_, r, _) = p.to_scale_rotation_translation(); ctrl(Affine3A::from_rotation_translation(r, p.transform_point3(Vec3::Z))) }
    fn start_hmd(&mut self, hmd_pose: Affine3A) { let mut c = self.aim(); c.grab_pressed = true; self.tick_hmd(hmd_pose, c, 1); assert!(grabbing(&self.st, OverlayId::Desktop(0))); }
    fn ctrl_to(&self, pos: Vec3) -> ControllerSample { let (dir, dist) = grab_parts(&self.st); let mut c = ctrl(Affine3A::from_translation(pos - dir * dist)); c.grab_pressed = true; c }
    fn settle_hmd(&mut self, pose: Affine3A, pos: Vec3, n: usize) { let c = self.ctrl_to(pos); self.tick_hmd(pose, c, n); }
}
#[test]
fn default_smoothing_sideways_desktop_grab_tilts_and_freezes() {
    let hp = Vec3::new(0.0, 1.6, 0.0); let mut h = H::new(cfg(AppConfig::default().input.grab_smoothing), hp); h.show_keyboard();
    assert_eq!(h.cfg.input.grab_smoothing, 0.65);
    let side = rot_pose(Quat::from_rotation_z(-HALF_PI), hp); let up = hmd_up_vector(side); assert!(vclose(up, Vec3::X, 1e-6));
    h.start_hmd(side); let p = hp + Vec3::new(0.5, 0.0, -1.2); let target = facing_hmd_rotation_with_up(p, hp, up, Quat::IDENTITY); let expected = proj_up(up, p, hp);
    let c = h.ctrl_to(p); let before = rot(h.win().pose); let gap = ang(before, target); assert!(gap > 1.0);
    h.tick_hmd(side, c, 1); let r1 = rot(h.win().pose); let moved = ang(before, r1);
    assert!(moved > 0.02 && moved < gap * 0.95, "first tick snapped or stalled: moved={moved} gap={gap}");
    let mut prev = r1;
    for tick in 0..59 {
        h.tick_hmd(side, c, 1); let w = h.win();
        assert!(w.pose.is_finite() && w.bar_pose.is_finite() && h.st.keyboard_pose.is_finite(), "tick {tick}");
        let r = rot(w.pose); assert!(ang(prev, r) < 0.5, "roll jump tick {tick}"); prev = r;
    }
    let w = h.win(); let r = rot(w.pose);
    assert!((Vec3::from(w.pose.translation) - p).length() < 1e-3 && ang(r, target) < 0.01 && vclose(r * Vec3::Y, expected, 0.02), "final {:?}", r * Vec3::Y);
    close(w.bar_pose, desktop_bar_relative_pose(w.pose, w.size.1), 1e-4); close(h.st.keyboard_pose, expected_kb(&h.cfg, w), 1e-4);
    let (wp, bp, kb) = (w.pose, w.bar_pose, h.st.keyboard_pose);
    let mut rel = h.ctrl_to(p); rel.grab_pressed = false; h.tick_hmd(hmd(hp), rel, 8); assert!(!grabbing(&h.st, OverlayId::Desktop(0)));
    close(h.win().pose, wp, 1e-5); close(h.win().bar_pose, bp, 1e-5); close(h.st.keyboard_pose, kb, 1e-5);
}
#[test]
fn default_smoothing_sideways_keyboard_grab_tilts_and_freezes() {
    let hp = Vec3::new(0.0, 1.6, 0.0); let mut h = H::new(cfg(AppConfig::default().input.grab_smoothing), hp); h.show_keyboard();
    let side = rot_pose(Quat::from_rotation_z(-HALF_PI), hp); let up = hmd_up_vector(side);
    let mut grab = aim_at_keyboard_key(&h.st, KeyboardLayoutKind::Jis, "a"); grab.grab_pressed = true;
    let before = rot(h.st.keyboard_pose); h.tick_hmd(side, grab, 1); assert!(grabbing(&h.st, OverlayId::Keyboard));
    let p = hp + Vec3::new(0.0, 0.0, -1.3); let target = facing_hmd_rotation_with_up(p, hp, up, Quat::IDENTITY); let c = h.ctrl_to(p);
    let gap = ang(before, target); assert!(gap > 1.0);
    h.tick_hmd(side, c, 1); let r1 = rot(h.st.keyboard_pose); let moved = ang(before, r1);
    assert!(moved > 0.02 && moved < gap * 0.95, "kb first tick snapped or stalled: moved={moved} gap={gap}");
    let mut prev = r1;
    for tick in 0..59 {
        h.tick_hmd(side, c, 1); assert!(h.st.keyboard_pose.is_finite(), "tick {tick}");
        let r = rot(h.st.keyboard_pose); assert!(ang(prev, r) < 0.5, "kb jump tick {tick}"); prev = r;
    }
    let r = rot(h.st.keyboard_pose);
    assert!((Vec3::from(h.st.keyboard_pose.translation) - p).length() < 1e-3 && ang(r, target) < 0.01 && vclose(r * Vec3::Y, proj_up(up, p, hp), 0.02), "kb final {:?}", r * Vec3::Y);
    let frozen = h.st.keyboard_pose; let mut rel = h.ctrl_to(p); rel.grab_pressed = false; h.tick_hmd(hmd(hp), rel, 8);
    assert!(!grabbing(&h.st, OverlayId::Keyboard)); close(h.st.keyboard_pose, frozen, 1e-5);
}
#[test]
fn inverted_roll_aligns_upside_down_without_spin() {
    let hp = Vec3::new(0.0, 1.6, 0.0); let inv = rot_pose(Quat::from_rotation_z(PI), hp);
    let up = hmd_up_vector(inv); assert!(vclose(up, Vec3::NEG_Y, 1e-5));
    let p = hp + Vec3::new(0.6, 0.0, -1.2); let fb = Quat::from_rotation_y(0.4);
    let q = facing_hmd_rotation_with_up(p, hp, up, fb); let expected = proj_up(up, p, hp);
    assert!(unit(q) && faces(q, p, hp, 0.999) && vclose(q * Vec3::Y, expected, 1e-4) && (q * Vec3::Y).dot(Vec3::NEG_Y) > 0.99);
    let mut h = H::new(cfg(0.65), hp); let target = facing_hmd_rotation_with_up(p, hp, up, Quat::IDENTITY);
    assert!(ang(rot(h.win().pose), target) > 2.5); h.start_hmd(inv); let c = h.ctrl_to(p); let mut prev = rot(h.win().pose);
    for tick in 0..60 {
        h.tick_hmd(inv, c, 1); let w = h.win(); assert!(w.pose.is_finite() && w.bar_pose.is_finite(), "tick {tick}");
        let r = rot(w.pose); assert!(ang(prev, r) < 0.7, "flip/spin tick {tick}"); prev = r;
    }
    let w = h.win(); let r = rot(w.pose);
    assert!((Vec3::from(w.pose.translation) - p).length() < 1e-3 && ang(r, target) < 0.01 && faces(r, p, hp, 0.999), "inverted grab {:?}", r);
    assert!(vclose(r * Vec3::Y, expected, 0.02) && (r * Vec3::Y).dot(Vec3::NEG_Y) > 0.999, "up {:?}", r * Vec3::Y);
}
#[test]
fn pole_cone_boundary_uses_tilted_up_hint() {
    let up_hint = Vec3::X; let fb = Quat::from_rotation_y(1.1);
    let dir = |deg: f32| { let t = deg.to_radians(); Vec3::new(t.cos(), 0.0, t.sin()) };
    let inside = dir(4.8); let q_in = facing_hmd_rotation_with_up(-inside * 1.4, Vec3::ZERO, up_hint, fb);
    assert!(unit(q_in) && ang(q_in, fb) < 1e-4, "inside cone must fallback: {q_in:?}");
    let outside = dir(5.3); let ov = -outside * 1.4; let q_out = facing_hmd_rotation_with_up(ov, Vec3::ZERO, up_hint, fb);
    assert!(unit(q_out) && faces(q_out, ov, Vec3::ZERO, 0.9999) && vclose(q_out * Vec3::Y, proj_up(up_hint, ov, Vec3::ZERO), 1e-4), "outside {:?}", q_out * Vec3::Y);
    assert!(ang(q_out, fb) > 0.2, "outside returned fallback");
}
#[test]
fn lying_on_back_overhead_grab_syncs_window_bar_and_keyboard() {
    let hp = Vec3::ZERO; let mut h = H::new(cfg(0.0), hp); h.show_keyboard();
    let back = rot_pose(Quat::from_rotation_x(HALF_PI), hp); let up = hmd_up_vector(back); assert!(vclose(up, Vec3::Z, 1e-6));
    h.start_hmd(back); let p = Vec3::new(0.0, 3.0, 0.0); let c = h.ctrl_to(p);
    let target = facing_hmd_rotation_with_up(p, hp, up, Quat::IDENTITY); let mut prev = rot(h.win().pose); let mut prev_kb = rot(h.st.keyboard_pose);
    for tick in 0..90 {
        h.tick_hmd(back, c, 1); let w = h.win();
        assert!(w.pose.is_finite() && w.bar_pose.is_finite() && h.st.keyboard_pose.is_finite(), "tick {tick}");
        let r = rot(w.pose); let kb = rot(h.st.keyboard_pose); assert!(ang(prev, r) < 0.5 && ang(prev_kb, kb) < 0.5, "pole spin tick {tick}"); prev = r; prev_kb = kb;
    }
    let w = h.win(); let r = rot(w.pose);
    assert!((Vec3::from(w.pose.translation) - p).length() < 1e-3 && ang(r, target) < 0.01 && faces(r, p, hp, 0.999), "overhead {:?}", r);
    assert!(vclose(r * Vec3::Y, Vec3::Z, 0.02), "desktop up {:?}", r * Vec3::Y);
    close(w.bar_pose, desktop_bar_relative_pose(w.pose, w.size.1), 1e-4); close(h.st.keyboard_pose, expected_kb(&h.cfg, w), 1e-4);
    assert!((rot(h.st.keyboard_pose) * Vec3::Z).dot(Vec3::NEG_Y) > 0.85, "keyboard not facing user {:?}", rot(h.st.keyboard_pose) * Vec3::Z);
}
#[test]
fn huge_finite_values_never_yield_zero_or_nan() {
    let hp = Vec3::new(0.0, 1.6, 0.0); let fb = Quat::from_rotation_x(0.3);
    for m in [Affine3A::from_mat3_translation(Mat3::from_diagonal(Vec3::splat(1e20)), hp), Affine3A::from_mat3_translation(Mat3::from_cols(Vec3::X, Vec3::splat(1e20), Vec3::Z), hp)] {
        assert_eq!(hmd_up_vector(m), Vec3::Y, "{m:?}");
    }
    let p = hp + Vec3::new(0.8, 0.0, -1.1); let q_up = facing_hmd_rotation_with_up(p, hp, Vec3::splat(1e20), fb);
    assert!(unit(q_up) && ang(q_up, facing_hmd_rotation(p, hp, fb)) < 1e-4, "huge up_hint: {q_up:?}");
    for (o, hpos) in [(Vec3::splat(1e20), Vec3::ZERO), (Vec3::ZERO, Vec3::splat(1e20)), (Vec3::new(1e20, 0.0, 0.0), Vec3::new(-1e20, 0.0, 0.0))] {
        let q = facing_hmd_rotation_with_up(o, hpos, Vec3::X, fb);
        assert!(unit(q) && ang(q, fb) < 1e-4, "huge pos {o:?}/{hpos:?}: {q:?}");
    }
    for hfb in [Quat::from_xyzw(1e20, 0.0, 0.0, 1.0), Quat::from_xyzw(1e20, 1e20, 1e20, 1e20)] {
        let q = facing_hmd_rotation_with_up(Vec3::ZERO, Vec3::ZERO, Vec3::X, hfb);
        assert!(unit(q) && ang(q, Quat::IDENTITY) < 1e-4, "huge fallback {hfb:?}: {q:?}");
    }
    let q_valid = facing_hmd_rotation_with_up(p, hp, Vec3::X, Quat::from_xyzw(1e20, 0.0, 0.0, 1.0));
    assert!(unit(q_valid) && faces(q_valid, p, hp, 0.9999) && vclose(q_valid * Vec3::Y, proj_up(Vec3::X, p, hp), 1e-4), "huge fallback valid geometry");
}
#[test]
fn mirrored_matrix_falls_back_and_preserves_sideways_roll() {
    let hp = Vec3::new(0.0, 1.6, 0.0); let mirrored = Mat3::from_diagonal(Vec3::new(-1.0, 1.0, 1.0));
    assert_eq!(hmd_up_vector(Affine3A::from_mat3_translation(mirrored, hp)), Vec3::Y);
    let mut h = H::new(cfg(0.0), hp); let side = rot_pose(Quat::from_rotation_z(-HALF_PI), hp);
    h.start_hmd(side); let p = hp + Vec3::new(0.4, 0.0, -1.2); h.settle_hmd(side, p, 60);
    let held = rot(h.win().pose); assert!(vclose(held * Vec3::Y, proj_up(Vec3::X, p, hp), 0.02));
    let c = h.ctrl_to(p); let bad = Affine3A::from_mat3_translation(mirrored, hp);
    for tick in 0..6 {
        h.tick_hmd(bad, c, 1); let w = h.win(); let r = rot(w.pose);
        assert!(w.pose.is_finite() && w.bar_pose.is_finite() && h.st.keyboard_pose.is_finite(), "tick {tick}");
        assert!(ang(r, held) < 0.02 && vclose(r * Vec3::Y, held * Vec3::Y, 0.02), "mirrored snapped upright tick {tick}: {:?}", r * Vec3::Y);
    }
    h.tick_hmd(side, c, 1); assert!(ang(rot(h.win().pose), held) < 0.02, "valid side recovery jerked");
}
}
