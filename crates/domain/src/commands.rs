use glam::Affine3A;

use crate::state::AppState;
pub use crate::types::INITIAL_COMMAND_CAPACITY;
use crate::types::{
    DeviceRole, Hand, HapticKind, KeyVisualState, KeyboardLayoutKind, KeyboardSize, LaserVisual,
    MediaControlCmd, MouseBtn, OverlayId, WindowId,
};

/// Pre-allocated reusable command buffer cleared each tick to guarantee 0 allocations.
pub type CommandBuffer = Vec<AppCommand>;

/// Creates a new `CommandBuffer` with `INITIAL_COMMAND_CAPACITY`.
#[must_use]
pub fn new_command_buffer() -> CommandBuffer {
    Vec::with_capacity(INITIAL_COMMAND_CAPACITY)
}

/// Side-effect commands produced by `AppState::tick` for the imperative shell.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AppCommand {
    /// Moves the OS cursor in virtual desktop absolute coordinates (`0..=65535`).
    MoveMouseAbs { x: i32, y: i32 },
    /// Presses or releases a mouse button.
    MouseButton { button: MouseBtn, pressed: bool },
    /// Emits a vertical mouse wheel delta (`WHEEL_DELTA` units, e.g. `120`).
    MouseWheel { delta: i32 },
    /// Emits a hardware scancode keyboard event (`KEYEVENTF_SCANCODE`).
    KeyScanCode {
        scancode: u16,
        extended: bool,
        pressed: bool,
    },
    /// Safety command instructing the shell to release any stuck buttons or keys.
    ReleaseAllInputs,
    /// Updates an overlay's world-space transform.
    SetOverlayTransform {
        target: OverlayId,
        transform: Affine3A,
    },
    /// Updates an overlay's transform relative to a tracked device role.
    SetOverlayTransformTrackedDevice {
        target: OverlayId,
        role: DeviceRole,
        transform: Affine3A,
    },
    /// Shows or hides an overlay.
    SetOverlayVisible { target: OverlayId, visible: bool },
    /// Sets an overlay's physical width in meters.
    SetOverlayWidth {
        target: OverlayId,
        width_meters: f32,
    },
    /// Sets an overlay's alpha opacity (`0.1..=1.0`).
    SetOverlayAlpha { target: OverlayId, alpha: f32 },
    /// Updates a hand's laser billboard pose, UV crop, and hit dot.
    UpdateLaser { hand: Hand, visual: LaserVisual },
    /// Enables or disables the high-priority OpenVR action set.
    SetHighPriorityActionSet { active: bool },
    /// Attaches or rebinds a desktop window to a monitor with its requested capture FPS.
    AttachWindowMonitor {
        window_id: WindowId,
        monitor_idx: usize,
        fps: u32,
    },
    /// Detaches a deleted desktop window from the WGC capture hub.
    DetachWindow { window_id: WindowId },
    /// Updates a desktop window's requested WGC capture FPS.
    SetWindowFps { window_id: WindowId, fps: u32 },
    /// Requests differential redraw of a single key on the VR keyboard texture.
    RedrawKeyboardKey { key_idx: u8, state: KeyVisualState },
    /// Requests a full redraw of the VR keyboard texture (shift/lock state refresh).
    RedrawKeyboardFull,
    /// Requests rebuilding the keyboard base texture for a new layout and size preset.
    SetKeyboardLayout {
        kind: KeyboardLayoutKind,
        size: KeyboardSize,
    },
    /// Requests differential redraw of the wrist watch UI texture.
    RedrawWristUi,
    /// Requests redraw of the top wrist media satellite texture.
    RedrawWristMedia,
    /// Requests redraw of the right wrist battery satellite texture.
    RedrawWristBattery,
    /// Requests redraw of the left wrist toast satellite texture.
    RedrawWristToast,
    /// Forwards a media transport command to the media backend.
    MediaControl(MediaControlCmd),
    /// Requests redraw of a specific desktop window's control bar UI texture.
    RedrawDesktopBar(WindowId),
    /// Requests asynchronous atomic write-back of `config.toml`.
    SaveConfigAsync,
    /// Cycles to the next registered theme (handled by `ConfigWatcher`).
    CycleTheme,
    /// Triggers an OpenVR haptic vibration pulse on the given hand.
    TriggerHaptic { hand: Hand, kind: HapticKind },
    /// Dismisses a Windows OS notification by its listener id.
    DismissOsNotification { os_id: u32 },
    /// Requests a full redraw of the floating settings panel texture.
    RedrawSettings,
    /// Selects a theme by index from the settings theme picker.
    SelectTheme { index: usize },
    /// Removes a blocked notification app entry by index.
    UnblockNotificationApp { index: usize },
}

/// Pushes a haptic command when haptics are enabled with positive intensity.
pub fn emit_haptic(state: &AppState, hand: Hand, kind: HapticKind, out: &mut CommandBuffer) {
    let input = &state.config.input;
    if input.haptics_enabled && input.haptics_intensity.is_finite() && input.haptics_intensity > 0.0
    {
        out.push(AppCommand::TriggerHaptic { hand, kind });
    }
}

/// Pushes a keyboard haptic command when global haptics and keyboard intensity are enabled.
pub fn emit_keyboard_haptic(
    state: &AppState,
    hand: Hand,
    kind: HapticKind,
    out: &mut CommandBuffer,
) {
    let input = &state.config.input;
    let intensity = state.config.keyboard.haptics_intensity;
    if input.haptics_enabled && intensity.is_finite() && intensity > 0.0 {
        out.push(AppCommand::TriggerHaptic { hand, kind });
    }
}

/// Pushes a notification haptic pulse when haptics and notification intensity are enabled.
pub fn emit_notification_haptic(state: &AppState, hand: Hand, out: &mut CommandBuffer) {
    let input = &state.config.input;
    let intensity = state.config.notifications.haptics_intensity;
    if input.haptics_enabled && intensity.is_finite() && intensity > 0.0 {
        out.push(AppCommand::TriggerHaptic {
            hand,
            kind: HapticKind::Notification,
        });
    }
}
