use domain::{AppCommand, AppState, HapticKind, OverlayId};
use platform_win::{CapturedTexture, MonitorSnapshot, WgcCapturer};
use vr_openvr::{OverlayManager, VrContext, VrInputAdapter};

use crate::config_watcher::ConfigWatcher;
use crate::desktop_bar_ui::DesktopBarSnapshot;
use crate::wrist_ui::WristUiSnapshot;

use super::{CommandExecutor, textures};

pub(super) struct DispatchCtx<'a> {
    pub state: &'a AppState,
    pub capturer: &'a mut WgcCapturer,
    pub overlays: &'a OverlayManager,
    pub monitors: &'a MonitorSnapshot,
    pub config_watcher: &'a ConfigWatcher,
    pub last_desktop_tex: &'a mut Option<CapturedTexture>,
    pub clock_hms: (u8, u8, u8),
    pub vr_input: &'a VrInputAdapter,
    pub vr_ctx: &'a VrContext,
}

impl CommandExecutor {
    pub(super) fn dispatch_one(&mut self, cmd: AppCommand, ctx: &mut DispatchCtx<'_>) {
        match cmd {
            AppCommand::MoveMouseAbs { x, y } => {
                let _ = self.input_sender.queue_mouse_move(x, y);
            }
            AppCommand::MouseButton { button, pressed } => {
                let _ = self.input_sender.queue_mouse_button(button, pressed);
            }
            AppCommand::MouseWheel { delta } => {
                let _ = self.input_sender.queue_mouse_wheel(delta);
            }
            AppCommand::KeyScanCode {
                scancode,
                extended,
                pressed,
            } => {
                let _ = self
                    .input_sender
                    .queue_key_scancode(scancode, extended, pressed);
            }
            AppCommand::ReleaseAllInputs => self.release_all_inputs(),
            AppCommand::SetOverlayTransform { target, transform } => {
                let _ = ctx.overlays.set_transform_absolute(target, transform);
            }
            AppCommand::SetOverlayTransformTrackedDevice {
                target,
                role,
                transform,
            } => {
                let _ = ctx.overlays.set_transform_for_role(target, role, transform);
            }
            AppCommand::SetOverlayVisible { target, visible } => {
                let _ = ctx.overlays.set_visible(target, visible);
            }
            AppCommand::SetOverlayWidth {
                target,
                width_meters,
            } => {
                let _ = ctx.overlays.set_width_meters(target, width_meters);
            }
            AppCommand::SetOverlayAlpha { target, alpha } => {
                let _ = ctx.overlays.set_alpha(target, alpha);
            }
            AppCommand::UpdateLaser(visual) => {
                let show_beam = ctx.state.effective_config().display.show_laser_beam;
                let _ = ctx.overlays.update_laser_with_beam(&visual, show_beam);
            }
            AppCommand::SetHighPriorityActionSet { .. } => {}
            AppCommand::SwitchMonitor { index } => {
                if let Ok(hmon) = ctx.monitors.hmonitor_at(index) {
                    let _ = ctx.overlays.clear_texture(OverlayId::Desktop);
                    *ctx.last_desktop_tex = None;
                    if let Err(err) = ctx.capturer.switch_monitor(hmon) {
                        eprintln!("[capture] switch_monitor({index}) failed: {err}");
                    }
                }
            }
            AppCommand::RedrawKeyboardKey {
                key_idx,
                state: key_state,
            } => {
                if let Some(dirty) = self.keyboard_renderer.redraw_key(key_idx, key_state)
                    && let Some(tex) = self.keyboard_texture.as_ref()
                {
                    textures::upload_keyboard_rect(
                        ctx.capturer.d3d(),
                        ctx.overlays,
                        tex,
                        &self.keyboard_renderer,
                        dirty,
                    );
                }
            }
            AppCommand::SetKeyboardLayout(kind) => {
                let dirty = self.keyboard_renderer.set_layout(kind);
                if let Some(tex) = self.keyboard_texture.as_ref() {
                    textures::upload_keyboard_rect(
                        ctx.capturer.d3d(),
                        ctx.overlays,
                        tex,
                        &self.keyboard_renderer,
                        dirty,
                    );
                }
            }
            AppCommand::RedrawWristUi => {
                let snap = WristUiSnapshot::from_state(ctx.state, ctx.clock_hms);
                let (bytes, dirty_opt) = self.wrist_renderer.render_diff(&snap);
                if let Some(tex) = self.wrist_texture.as_ref() {
                    match dirty_opt {
                        Some(rect) => textures::upload_wrist_rect(
                            ctx.capturer.d3d(),
                            ctx.overlays,
                            tex,
                            bytes,
                            rect,
                        ),
                        None => {
                            textures::upload_wrist_full(
                                ctx.capturer.d3d(),
                                ctx.overlays,
                                tex,
                                bytes,
                            );
                        }
                    }
                }
            }
            AppCommand::RedrawDesktopBar => {
                let snap = DesktopBarSnapshot::from_state(ctx.state);
                let bytes = self.desktop_bar_renderer.render(&snap);
                if let Some(tex) = self.desktop_bar_texture.as_ref() {
                    textures::upload_desktop_bar_full(ctx.capturer.d3d(), ctx.overlays, tex, bytes);
                }
            }
            AppCommand::SaveConfigAsync => {
                let cfg = *ctx.state.effective_config();
                ctx.capturer.set_capture_fps(cfg.performance.capture_fps);
                ctx.config_watcher.request_save(cfg);
            }
            AppCommand::TriggerHaptic { hand, kind } => {
                let (duration, frequency, base_amp) = match kind {
                    HapticKind::HoverTick => (0.004, 200.0, 0.10),
                    HapticKind::KeyPress => (0.040, 160.0, 0.95),
                    HapticKind::ButtonConfirm => (0.035, 140.0, 0.85),
                };
                let intensity = ctx.state.config.input.haptics_intensity;
                let scale = if intensity.is_finite() {
                    intensity.clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let amplitude = (base_amp * scale).clamp(0.0, 1.0);
                if let Err(err) = ctx
                    .vr_input
                    .trigger_haptic(ctx.vr_ctx, hand, duration, frequency, amplitude)
                {
                    eprintln!("[haptic] trigger_haptic failed: {err}");
                }
            }
        }
    }
}
