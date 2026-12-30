use core::fmt::{self, Write};

use domain::{
    DeviceBattery, DeviceRole, Language, Rgba8, ThemePalette, ToastKind, WallClockKey, WristToast,
    normalize_battery,
};

/// Fixed-capacity stack string for allocation-free text formatting in UI redraw paths.
pub(crate) struct StackStr<const N: usize> {
    buf: [u8; N],
    len: usize,
}

impl<const N: usize> StackStr<N> {
    pub(crate) const fn new() -> Self {
        Self {
            buf: [0; N],
            len: 0,
        }
    }

    pub(crate) fn as_str(&self) -> &str {
        core::str::from_utf8(&self.buf[..self.len]).unwrap_or("")
    }

    pub(crate) fn push_str(&mut self, text: &str) {
        let _ = Write::write_str(self, text);
    }
}

impl<const N: usize> Write for StackStr<N> {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        let bytes = s.as_bytes();
        let Some(end) = self.len.checked_add(bytes.len()) else {
            return Err(fmt::Error);
        };
        if end > N {
            return Err(fmt::Error);
        }
        self.buf[self.len..end].copy_from_slice(bytes);
        self.len = end;
        Ok(())
    }
}

pub(crate) fn with_alpha(color: Rgba8, scale: f32) -> Rgba8 {
    let alpha = (f32::from(color.a()) * scale).round().clamp(0.0, 255.0) as u8;
    color.with_alpha(alpha)
}

pub(crate) fn control_fill(pressed: bool, hovered: bool, palette: &ThemePalette) -> Rgba8 {
    if pressed {
        palette.surface_pressed
    } else if hovered {
        palette.surface_hover
    } else {
        palette.surface
    }
}

pub(crate) fn battery_color(bat: DeviceBattery, palette: &ThemePalette) -> Rgba8 {
    let (present, pct, is_charging) = normalize_battery(bat);
    if !present {
        return palette.text_secondary;
    }
    if is_charging {
        return palette.charging;
    }
    if pct < 20 {
        palette.danger
    } else if pct < 50 {
        palette.warning
    } else {
        palette.accent
    }
}

pub(crate) fn battery_changed(a: DeviceBattery, b: DeviceBattery) -> bool {
    normalize_battery(a) != normalize_battery(b)
}

pub(super) fn float_changed(a: f32, b: f32) -> bool {
    if !a.is_finite() || !b.is_finite() {
        a.to_bits() != b.to_bits()
    } else {
        (a - b).abs() > 1e-5
    }
}

pub(super) fn format_date(clock: WallClockKey, lang: Language, buf: &mut StackStr<24>) -> &str {
    let weekday = &crate::i18n::strings(lang).weekdays[usize::from(clock.weekday.min(6))];
    let _ = write!(buf, "{:02}/{:02} ({weekday})", clock.month, clock.day);
    buf.as_str()
}

pub(super) fn format_hhmm(clock: WallClockKey) -> (StackStr<4>, StackStr<4>) {
    let mut hh = StackStr::<4>::new();
    let mut mm = StackStr::<4>::new();
    let _ = write!(&mut hh, "{:02}", clock.hour);
    let _ = write!(&mut mm, "{:02}", clock.minute);
    (hh, mm)
}

pub(crate) fn format_percent(percent: u8, buf: &mut StackStr<8>) -> &str {
    let _ = write!(buf, "{percent}%");
    buf.as_str()
}

pub(super) fn format_diagonal(meters: f32, buf: &mut StackStr<16>) -> &str {
    let value = if meters.is_finite() {
        meters.clamp(0.0, 99.99)
    } else {
        0.0
    };
    let _ = write!(buf, "{value:.2}m");
    buf.as_str()
}

pub(crate) fn device_label(slot: usize, lang: Language, buf: &mut StackStr<16>) -> &str {
    let s = crate::i18n::strings(lang);
    match slot {
        0 => buf.push_str(&s.device_hmd),
        1 => buf.push_str(&s.device_left_hand),
        2 => buf.push_str(&s.device_right_hand),
        3..=15 => {
            let _ = write!(buf, "T{}", slot - 2);
        }
        _ => {}
    }
    buf.as_str()
}

pub(crate) fn format_toast(toast: WristToast, lang: Language, buf: &mut StackStr<128>) -> &str {
    let s = crate::i18n::strings(lang);
    let suffix = &s.low_battery_suffix;
    match toast.kind {
        ToastKind::LowBattery { role, percent } => match role {
            DeviceRole::Hmd => {
                let _ = write!(buf, "{} {suffix} {percent}%", s.device_hmd);
            }
            DeviceRole::LeftController => {
                let _ = write!(buf, "{} {suffix} {percent}%", s.device_left_hand);
            }
            DeviceRole::RightController => {
                let _ = write!(buf, "{} {suffix} {percent}%", s.device_right_hand);
            }
            DeviceRole::Tracker(n) => {
                let _ = write!(buf, "T{} {suffix} {percent}%", u16::from(n) + 1);
            }
        },
        ToastKind::Notice(msg) => buf.push_str(msg.as_str()),
        ToastKind::Windows { .. } => {}
    }
    buf.as_str()
}
