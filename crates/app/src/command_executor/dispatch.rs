use domain::{AppCommand, AppState, MAX_DESKTOP_WINDOWS, OverlayId, WallClockKey};
use platform_win::{
    CapturedTexture, MediaService, MonitorCaptureHub, MonitorSnapshot, NotificationService,
};
use ui_renderer::{DesktopBarRenderSnapshot, WristRenderSnapshot};
use vr_openvr::{OverlayManager, VrContext, VrInputAdapter};

use crate::config_watcher::ConfigWatcher;

use super::CommandExecutor;
use super::log_helpers::log_err;

pub(super) struct DispatchCtx<'a> {
    pub state: &'a AppState,
    pub(super) capture_hub: &'a mut MonitorCaptureHub,
    pub(super) overlays: &'a OverlayManager,
    pub monitors: &'a MonitorSnapshot,
    pub config_watcher: &'a ConfigWatcher,
    pub last_desktop_texs: &'a mut [Option<CapturedTexture>; MAX_DESKTOP_WINDOWS],
    pub clock_key: WallClockKey,
    pub frame_index: u64,
    pub now_ms: u64,
    pub vr_input: &'a VrInputAdapter,
    pub vr_ctx: &'a VrContext,
    pub(super) media_service: &'a MediaService,
    pub(super) notification_service: &'a NotificationService,
}

impl CommandExecutor {
    pub(super) fn dispatch_one(&mut self, cmd: AppCommand, ctx: &mut DispatchCtx<'_>) {
        match cmd {
            AppCommand::MoveMouseAbs { x, y } => {
                let res = self.input_sender.queue_mouse_move(x, y);
                log_err!("[input] queue_mouse_move", res);
            }
            AppCommand::MouseButton { button, pressed } => {
                let res = self.input_sender.queue_mouse_button(button, pressed);
                log_err!("[input] queue_mouse_button", res);
            }
            AppCommand::MouseWheel { delta } => {
                let res = self.input_sender.queue_mouse_wheel(delta);
                log_err!("[input] queue_mouse_wheel", res);
            }
            AppCommand::KeyScanCode {
                scancode,
                extended,
                pressed,
            } => {
                let res = self
                    .input_sender
                    .queue_key_scancode(scancode, extended, pressed);
                log_err!("[input] queue_key_scancode", res);
            }
            AppCommand::ReleaseAllInputs => self.release_all_inputs(),
            AppCommand::SetOverlayTransform { target, transform } => {
                let res = ctx.overlays.set_transform_absolute(target, transform);
                log_err!("[overlay] set_transform_absolute", res);
            }
            AppCommand::SetOverlayTransformTrackedDevice {
                target,
                role,
                transform,
            } => {
                let res = ctx.overlays.set_transform_for_role(target, role, transform);
                log_err!("[overlay] set_transform_for_role", res);
            }
            AppCommand::SetOverlayVisible { target, visible } => {
                let res = ctx.overlays.set_visible(target, visible);
                log_err!("[overlay] set_visible", res);
            }
            AppCommand::SetOverlayWidth {
                target,
                width_meters,
            } => {
                let res = ctx.overlays.set_width_meters(target, width_meters);
                log_err!("[overlay] set_width_meters", res);
            }
            AppCommand::SetOverlayAlpha { target, alpha } => {
                let res = ctx.overlays.set_alpha(target, alpha);
                log_err!("[overlay] set_alpha", res);
            }
            AppCommand::UpdateLaser { hand, visual } => {
                let show_beam = ctx.state.effective_config().display.show_laser_beam;
                let res = ctx.overlays.update_laser_for_hand(hand, &visual, show_beam);
                log_err!("[overlay] update_laser_for_hand", res);
            }
            AppCommand::SetHighPriorityActionSet { .. } => {}
            AppCommand::AttachWindowMonitor {
                window_id,
                monitor_idx,
                fps,
            } => {
                let wid = usize::from(window_id);
                if wid >= MAX_DESKTOP_WINDOWS {
                    return;
                }
                let res = ctx.overlays.clear_texture(OverlayId::Desktop(window_id));
                log_err!("[overlay] clear_texture(Desktop)", res);
                ctx.last_desktop_texs[wid] = None;
                match ctx.monitors.hmonitor_at(monitor_idx) {
                    Ok(hmon) => {
                        if let Err(err) = ctx.capture_hub.attach_window(window_id, hmon, fps) {
                            log::error!(
                                "[capture] attach_window({window_id}, mon={monitor_idx}, fps={fps}) failed: {err}"
                            );
                        }
                    }
                    Err(err) => {
                        log::error!(
                            "[capture] hmonitor_at({monitor_idx}) for window {window_id} failed: {err}"
                        );
                        ctx.capture_hub.detach_window(window_id);
                    }
                }
            }
            AppCommand::DetachWindow { window_id } => {
                let res = ctx.overlays.clear_texture(OverlayId::Desktop(window_id));
                log_err!("[overlay] clear_texture(Desktop)", res);
                if let Some(slot) = ctx.last_desktop_texs.get_mut(usize::from(window_id)) {
                    *slot = None;
                }
                ctx.capture_hub.detach_window(window_id);
                let res = ctx.overlays.clear_texture(OverlayId::DesktopBar(window_id));
                log_err!("[overlay] clear_texture(DesktopBar)", res);
                self.ui_bridge.release_desktop_bar_texture(window_id);
            }
            AppCommand::SetWindowFps { window_id, fps } => {
                ctx.capture_hub.set_window_fps(window_id, fps);
            }
            AppCommand::RedrawKeyboardKey {
                key_idx,
                state: key_state,
            } => {
                self.ui_bridge.redraw_keyboard_key(
                    ctx.capture_hub.d3d(),
                    ctx.overlays,
                    key_idx,
                    key_state,
                );
            }
            AppCommand::RedrawKeyboardFull => {
                self.ui_bridge.render_and_upload_keyboard_full_for_state(
                    ctx.capture_hub.d3d(),
                    ctx.overlays,
                    ctx.state,
                );
            }
            AppCommand::SetKeyboardLayout { kind, size } => {
                self.ui_bridge.sync_keyboard_modifiers(
                    ctx.state.keyboard.is_shift_active(),
                    ctx.state.keyboard.os_locks.caps_lock,
                    ctx.state.keyboard.os_locks,
                );
                self.ui_bridge.set_keyboard_layout(
                    ctx.capture_hub.d3d(),
                    ctx.overlays,
                    kind,
                    size,
                    ctx.frame_index,
                );
            }
            AppCommand::RedrawWristUi => {
                let snap = WristRenderSnapshot::from_state(ctx.state, ctx.clock_key);
                self.ui_bridge
                    .render_and_upload_wrist(ctx.capture_hub.d3d(), ctx.overlays, &snap);
            }
            AppCommand::RedrawWristMedia => self.redraw_wrist_media(ctx),
            AppCommand::RedrawWristBattery => self.redraw_wrist_battery(ctx),
            AppCommand::RedrawWristToast => self.redraw_wrist_toast(ctx),
            AppCommand::MediaControl(cmd) => ctx.media_service.send_command(cmd),
            AppCommand::RedrawDesktopBar(window_id) => {
                if let Some(snap) = DesktopBarRenderSnapshot::from_state(ctx.state, window_id) {
                    self.ui_bridge.render_and_upload_desktop_bar(
                        window_id,
                        ctx.capture_hub.d3d(),
                        ctx.overlays,
                        &snap,
                    );
                }
            }
            AppCommand::SaveConfigAsync => {
                let cfg = *ctx.state.effective_config();
                ctx.config_watcher.request_save(cfg);
            }
            AppCommand::CycleTheme => {
                let _ = ctx
                    .config_watcher
                    .cycle_theme(*ctx.state.effective_config());
            }
            AppCommand::TriggerHaptic { hand, kind } => {
                super::haptics::dispatch_haptic(ctx.vr_input, ctx.vr_ctx, ctx.state, hand, kind);
            }
            AppCommand::DismissOsNotification { os_id } => {
                ctx.notification_service.dismiss(os_id);
            }
            AppCommand::RedrawSettings => self.redraw_settings(ctx),
            AppCommand::SelectTheme { index } => self.select_theme(ctx, index),
            AppCommand::UnblockNotificationApp { index } => {
                self.unblock_notification_app(ctx, index)
            }
        }
    }
}
