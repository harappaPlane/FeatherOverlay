use arrayvec::ArrayString;

use crate::types::{DeviceRole, WindowId};

pub type ToastMessage = ArrayString<64>;

/// Selectable per-window WGC capture FPS presets in the desktop bar popover.
pub const DESKTOP_FPS_PRESETS: [u32; 3] = [30, 60, 90];

/// Minimum selectable window opacity percentage (`10%`).
pub const MIN_OPACITY_PERCENT: u8 = 10;

/// Maximum selectable window opacity percentage (`100%`).
pub const MAX_OPACITY_PERCENT: u8 = 100;

/// Opacity slider step granularity in percentage points (`1` = 1% steps; tunable to `5` for coarser stepping).
pub const OPACITY_STEP_PERCENT: u8 = 1;

/// Exclusive popover state across all desktop window control bars.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum DesktopBarPopover {
    #[default]
    None,
    WindowSettings(WindowId),
}

/// Interactive element on a desktop window's bottom-center control bar and settings popover.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DesktopBarAction {
    ToggleLock,
    ToggleSettings,
    DeleteWindow,
    SelectMonitor(usize),
    SetFps(u32),
    SetOpacityPercent(u8),
}

/// 1分単位のローカル壁時計キー（秒は含めない）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct WallClockKey {
    pub month: u8,   // 1..=12
    pub day: u8,     // 1..=31
    pub weekday: u8, // 0=Sun..=6=Sat (Win32 SYSTEMTIME.wDayOfWeek 準拠)
    pub hour: u8,    // 0..=23
    pub minute: u8,  // 0..=59
}

impl WallClockKey {
    #[must_use]
    pub const fn new(month: u8, day: u8, weekday: u8, hour: u8, minute: u8) -> Self {
        Self {
            month: if month < 1 {
                1
            } else if month > 12 {
                12
            } else {
                month
            },
            day: if day < 1 {
                1
            } else if day > 31 {
                31
            } else {
                day
            },
            weekday: if weekday > 6 { 6 } else { weekday },
            hour: if hour > 23 { 23 } else { hour },
            minute: if minute > 59 { 59 } else { minute },
        }
    }
}

/// Maximum number of queued wrist toast notifications (fixed ring buffer).
pub const MAX_WRIST_TOASTS: usize = 16;

/// Number of toast cards visible at once on the left wrist satellite.
pub const WRIST_TOAST_VISIBLE_SLOTS: usize = 3;

/// Number of battery detail rows visible at once on the right wrist satellite.
pub const WRIST_BATTERY_VISIBLE_ROWS: usize = 3;

/// 手首ウォッチの 2 ビュー遷移。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum WristView {
    #[default]
    Home,
    QuickSettings,
}

/// 0アロケーション固定長トースト種別（String 禁止）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ToastKind {
    LowBattery { role: DeviceRole, percent: u8 },
    Notice(ToastMessage),
    Windows { os_id: u32 },
}

/// 手首オーバーレイ上部トースト枠へ表示するイベント（Copy 厳守）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WristToast {
    pub kind: ToastKind,
}

impl WristToast {
    #[must_use]
    pub const fn low_battery(role: DeviceRole, percent: u8) -> Self {
        Self {
            kind: ToastKind::LowBattery { role, percent },
        }
    }

    #[must_use]
    pub const fn windows(os_id: u32) -> Self {
        Self {
            kind: ToastKind::Windows { os_id },
        }
    }

    /// UTF-8 文字境界を保ちつつ最大 64 バイトへ切り詰めて生成する（パニックしない）。
    #[must_use]
    pub fn notice(text: &str) -> Self {
        let mut buf = ToastMessage::new();
        for ch in text.chars() {
            if buf.try_push(ch).is_err() {
                break;
            }
        }
        Self {
            kind: ToastKind::Notice(buf),
        }
    }
}

/// 手首ウォッチ UI 上の操作ターゲット兼アクション。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WristButtonAction {
    // 6ボタン独立ピルドック
    AddWindow,
    ToggleDesktop,
    ToggleKeyboard,
    ResetPose,
    ToggleMediaPlayer,
    ToggleQuickSettings,
    // バッテリー詳細トグル（Home 右下 88x60 領域）
    ToggleBatteryDetail,
    // 7行完結 QuickSettings
    CycleTheme,
    ToggleReduceTransparency,
    AdjustDiagonal(i8),
    ToggleKeyboardLayout,
    CycleKeyboardSize,
    ToggleWristHand,
    ToggleBlockVrInput,
    ToggleLanguage,
}

pub type WristHitTarget = WristButtonAction;

/// Pixel-space hit targets on the top media satellite (`512 x 116`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum WristMediaHit {
    Prev,
    PlayPause,
    Next,
    SeekBar(f32),
}

/// Hit targets on the left notification toast satellite (`424 x 468`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WristToastHit {
    ClearAll,
    DismissSlot(usize),
    Card(usize),
}

/// Media transport command emitted to the imperative media backend.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MediaControlCmd {
    PlayPause,
    Next,
    Prev,
    SeekRatio(f32),
}

/// Allocation-free per-tick media progress snapshot (`Copy`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MediaTickState {
    pub generation: u64,
    pub has_session: bool,
    pub is_playing: bool,
    pub can_seek: bool,
    pub position_secs: u32,
    pub duration_secs: u32,
}
