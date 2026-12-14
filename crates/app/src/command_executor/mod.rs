mod textures;

use domain::{AppCommand, AppState, KeyboardLayoutKind, OverlayId};
use platform_win::{D3dContext, MonitorSnapshot, PlatformResult, WgcCapturer, WinInputSender};
use vr_openvr::{KeyboardRenderer, OverlayManager};
use windows::Win32::Graphics::Direct3D11::ID3D11Texture2D;

use crate::config_watcher::ConfigWatcher;
use crate::wrist_ui::{WristUiRenderer, WristUiSnapshot};

pub use self::textures::{subregion_byte_offset, subregion_row_pitch};

/// Concrete imperative-shell dispatcher translating [`AppCommand`] slices directly
/// to `platform-win`, `vr-openvr`, `WristUiRenderer`, and `ConfigWatcher`.
pub struct CommandExecutor {
    input_sender: WinInputSender,
    keyboard_renderer: KeyboardRenderer,
    wrist_renderer: WristUiRenderer,
    keyboard_texture: ID3D11Texture2D,
    wrist_texture: ID3D11Texture2D,
    high_priority_active: bool,
}

impl CommandExecutor {
    /// Initializes UI renderers and allocates initial D3D11 BGRA8 textures.
    pub fn new(
        d3d: &D3dContext,
        overlays: &OverlayManager,
        layout: KeyboardLayoutKind,
    ) -> PlatformResult<Self> {
        let keyboard_renderer = KeyboardRenderer::new(layout);
        let wrist_renderer = WristUiRenderer::new();
        let (keyboard_texture, wrist_texture) =
            textures::create_ui_textures(d3d, overlays, &keyboard_renderer, &wrist_renderer)?;

        Ok(Self {
            input_sender: WinInputSender::new(),
            keyboard_renderer,
            wrist_renderer,
            keyboard_texture,
            wrist_texture,
            high_priority_active: false,
        })
    }

    /// Returns whether the high-priority OpenVR action set is currently active.
    #[must_use]
    pub const fn is_high_priority_active(&self) -> bool {
        self.high_priority_active
    }

    /// Releases any held mouse buttons or keyboard scancodes immediately.
    pub fn release_all_inputs(&mut self) {
        let _ = self.input_sender.release_all_stuck_inputs();
    }

    /// Recreates keyboard and wrist D3D11 textures after a D3D11 device-lost recovery.
    pub fn rebuild_ui_textures(
        &mut self,
        d3d: &D3dContext,
        overlays: &OverlayManager,
    ) -> PlatformResult<()> {
        let (kb_tex, wrist_tex) = textures::create_ui_textures(
            d3d,
            overlays,
            &self.keyboard_renderer,
            &self.wrist_renderer,
        )?;
        self.keyboard_texture = kb_tex;
        self.wrist_texture = wrist_tex;
        Ok(())
    }

    /// Dispatches all commands emitted by a single `AppState::tick`, batching
    /// Win32 mouse/keyboard inputs into one atomic `SendInput` call at tick end.
    #[allow(clippy::too_many_arguments)]
    pub fn execute(
        &mut self,
        commands: &[AppCommand],
        state: &AppState,
        capturer: &mut WgcCapturer,
        overlays: &OverlayManager,
        monitors: &MonitorSnapshot,
        config_watcher: &ConfigWatcher,
        clock_hms: (u8, u8, u8),
    ) {
        for &cmd in commands {
            self.dispatch_one(
                cmd,
                state,
                capturer,
                overlays,
                monitors,
                config_watcher,
                clock_hms,
            );
        }
        let _ = self.input_sender.flush_batch();
    }

    #[allow(clippy::too_many_arguments)]
    fn dispatch_one(
        &mut self,
        cmd: AppCommand,
        state: &AppState,
        capturer: &mut WgcCapturer,
        overlays: &OverlayManager,
        monitors: &MonitorSnapshot,
        config_watcher: &ConfigWatcher,
        clock_hms: (u8, u8, u8),
    ) {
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
                let _ = overlays.set_transform_absolute(target, transform);
            }
            AppCommand::SetOverlayTransformTrackedDevice {
                target,
                role,
                transform,
            } => {
                let _ = overlays.set_transform_for_role(target, role, transform);
            }
            AppCommand::SetOverlayVisible { target, visible } => {
                let _ = overlays.set_visible(target, visible);
            }
            AppCommand::SetOverlayWidth {
                target,
                width_meters,
            } => {
                let _ = overlays.set_width_meters(target, width_meters);
            }
            AppCommand::SetOverlayAlpha { target, alpha } => {
                let _ = overlays.set_alpha(target, alpha);
            }
            AppCommand::UpdateLaser(visual) => {
                let _ = overlays.update_laser(&visual);
            }
            AppCommand::SetHighPriorityActionSet { active } => {
                self.high_priority_active = active;
            }
            AppCommand::SwitchMonitor { index } => {
                if let Ok(hmon) = monitors.hmonitor_at(index) {
                    let _ = overlays.clear_texture(OverlayId::Desktop);
                    if let Err(err) = capturer.switch_monitor(hmon) {
                        eprintln!("[capture] switch_monitor({index}) failed: {err}");
                    }
                }
            }
            AppCommand::RedrawKeyboardKey {
                key_idx,
                state: key_state,
            } => {
                if let Some(dirty) = self.keyboard_renderer.redraw_key(key_idx, key_state) {
                    textures::upload_keyboard_rect(
                        capturer.d3d(),
                        overlays,
                        &self.keyboard_texture,
                        &self.keyboard_renderer,
                        dirty,
                    );
                }
            }
            AppCommand::SetKeyboardLayout(kind) => {
                let dirty = self.keyboard_renderer.set_layout(kind);
                textures::upload_keyboard_rect(
                    capturer.d3d(),
                    overlays,
                    &self.keyboard_texture,
                    &self.keyboard_renderer,
                    dirty,
                );
            }
            AppCommand::RedrawWristUi => {
                let snap = WristUiSnapshot::from_state(state, clock_hms);
                let bytes = self.wrist_renderer.render(&snap);
                textures::upload_wrist_full(capturer.d3d(), overlays, &self.wrist_texture, bytes);
            }
            AppCommand::SaveConfigAsync => {
                let cfg = *state.effective_config();
                capturer.set_capture_fps(cfg.performance.capture_fps);
                config_watcher.request_save(cfg);
            }
        }
    }
}
