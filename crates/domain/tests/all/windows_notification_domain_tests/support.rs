use crate::common::wrist_cfg_zero_offset;
use domain::{AppCommand, AppConfig, FrameInput, Hand, HapticKind, WristToast};

pub fn notification_cfg(enabled: bool, haptics_intensity: f32) -> AppConfig {
    let mut cfg = wrist_cfg_zero_offset();
    cfg.notifications.enabled = enabled;
    cfg.notifications.haptics_intensity = haptics_intensity;
    cfg
}

pub fn hidden_input(now_ms: u64, incoming_toast: Option<WristToast>) -> FrameInput {
    FrameInput {
        now_ms,
        dt_secs: 1.0 / 90.0,
        incoming_toast,
        ..Default::default()
    }
}

pub fn has_notification_haptic(cmds: &[AppCommand], hand: Hand) -> bool {
    cmds.contains(&AppCommand::TriggerHaptic {
        hand,
        kind: HapticKind::Notification,
    })
}
