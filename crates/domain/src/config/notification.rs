use serde::{Deserialize, Serialize};

/// Windows notification listener and haptic configuration.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NotificationConfig {
    pub enabled: bool,
    pub haptics_intensity: f32,
}

impl Default for NotificationConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            haptics_intensity: 0.40,
        }
    }
}
