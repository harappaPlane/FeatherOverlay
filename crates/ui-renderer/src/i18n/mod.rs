use std::sync::OnceLock;

use domain::Language;
use serde::Deserialize;

mod settings;
mod settings_texts;

pub use settings::SettingsStrings;

const JA_JSON: &str = include_str!("../../../../assets/locales/ja.json");
const EN_JSON: &str = include_str!("../../../../assets/locales/en.json");

static JA: OnceLock<UiStrings> = OnceLock::new();
static EN: OnceLock<UiStrings> = OnceLock::new();

/// Localized UI strings loaded from the embedded flat-schema locale JSON files.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UiStrings {
    pub language_label: String,
    pub back: String,
    pub battery_title: String,
    pub settings_title: String,
    pub quick_theme: String,
    pub quick_reduce_transparency: String,
    pub quick_screen_size: String,
    pub quick_keyboard: String,
    pub quick_wrist_hand: String,
    pub quick_block_vr_input: String,
    pub quick_language: String,
    pub state_on: String,
    pub state_off: String,
    pub hand_left: String,
    pub hand_right: String,
    pub kb_size_min: String,
    pub kb_size_compact: String,
    pub kb_size_full: String,
    pub device_hmd: String,
    pub device_left_hand: String,
    pub device_right_hand: String,
    pub low_battery_suffix: String,
    pub not_playing: String,
    pub waiting_for_media: String,
    pub clear_all: String,
    pub weekdays: [String; 7],
    pub bar_monitor: String,
    pub bar_fps: String,
    pub bar_opacity: String,
    pub low_battery_title: String,
    pub low_battery_subtitle: String,
    pub time_now: String,
    pub time_min_suffix: String,
    pub time_hour_suffix: String,
    pub settings: SettingsStrings,
}

impl UiStrings {
    /// Returns every localized string including all seven weekday labels.
    #[must_use]
    pub fn all_texts(&self) -> Vec<&str> {
        let mut texts = vec![
            self.language_label.as_str(),
            self.back.as_str(),
            self.battery_title.as_str(),
            self.settings_title.as_str(),
            self.quick_theme.as_str(),
            self.quick_reduce_transparency.as_str(),
            self.quick_screen_size.as_str(),
            self.quick_keyboard.as_str(),
            self.quick_wrist_hand.as_str(),
            self.quick_block_vr_input.as_str(),
            self.quick_language.as_str(),
            self.state_on.as_str(),
            self.state_off.as_str(),
            self.hand_left.as_str(),
            self.hand_right.as_str(),
            self.kb_size_min.as_str(),
            self.kb_size_compact.as_str(),
            self.kb_size_full.as_str(),
            self.device_hmd.as_str(),
            self.device_left_hand.as_str(),
            self.device_right_hand.as_str(),
            self.low_battery_suffix.as_str(),
            self.not_playing.as_str(),
            self.waiting_for_media.as_str(),
            self.clear_all.as_str(),
            self.bar_monitor.as_str(),
            self.bar_fps.as_str(),
            self.bar_opacity.as_str(),
            self.low_battery_title.as_str(),
            self.low_battery_subtitle.as_str(),
            self.time_now.as_str(),
            self.time_min_suffix.as_str(),
            self.time_hour_suffix.as_str(),
        ];
        texts.extend(self.weekdays.iter().map(String::as_str));
        texts.extend(self.settings.all_texts());
        texts
    }
}

fn load(raw: &str) -> UiStrings {
    serde_json::from_str(raw).expect("embedded locale JSON is valid")
}

/// Returns the cached localized strings for `lang` in O(1) after first use.
#[must_use]
pub fn strings(lang: Language) -> &'static UiStrings {
    match lang {
        Language::Ja => JA.get_or_init(|| load(JA_JSON)),
        Language::En => EN.get_or_init(|| load(EN_JSON)),
    }
}
