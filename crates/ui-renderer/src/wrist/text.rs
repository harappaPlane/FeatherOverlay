use core::fmt::{self, Write};

use domain::{
    DeviceBattery, DeviceRole, Rgba8, ThemePalette, ToastKind, WallClockKey, WristToast,
    normalize_battery,
};

/// Fixed-capacity stack string for allocation-free text formatting in UI redraw paths.
pub(super) struct StackStr<const N: usize> {
    buf: [u8; N],
    len: usize,
}

impl<const N: usize> StackStr<N> {
    pub(super) const fn new() -> Self {
        Self {
            buf: [0; N],
            len: 0,
        }
    }

    pub(super) fn as_str(&self) -> &str {
        core::str::from_utf8(&self.buf[..self.len]).unwrap_or("")
    }

    pub(super) fn push_str(&mut self, text: &str) {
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

pub(super) fn with_alpha(color: Rgba8, scale: f32) -> Rgba8 {
    let alpha = (f32::from(color.a()) * scale).round().clamp(0.0, 255.0) as u8;
    color.with_alpha(alpha)
}

pub(super) fn control_fill(pressed: bool, hovered: bool, palette: &ThemePalette) -> Rgba8 {
    if pressed {
        palette.surface_pressed
    } else if hovered {
        palette.surface_hover
    } else {
        palette.surface
    }
}

pub(super) fn battery_color(bat: DeviceBattery, palette: &ThemePalette) -> Rgba8 {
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

pub(super) fn battery_changed(a: DeviceBattery, b: DeviceBattery) -> bool {
    normalize_battery(a) != normalize_battery(b)
}

pub(super) fn float_changed(a: f32, b: f32) -> bool {
    if !a.is_finite() || !b.is_finite() {
        a.to_bits() != b.to_bits()
    } else {
        (a - b).abs() > 1e-5
    }
}

fn weekday_char(weekday: u8) -> char {
    match weekday {
        0 => '日',
        1 => '月',
        2 => '火',
        3 => '水',
        4 => '木',
        5 => '金',
        _ => '土',
    }
}

pub(super) fn format_date(clock: WallClockKey, buf: &mut StackStr<24>) -> &str {
    let _ = write!(
        buf,
        "{:02}/{:02} ({})",
        clock.month,
        clock.day,
        weekday_char(clock.weekday)
    );
    buf.as_str()
}

pub(super) fn format_hhmm(clock: WallClockKey) -> (StackStr<4>, StackStr<4>) {
    let mut hh = StackStr::<4>::new();
    let mut mm = StackStr::<4>::new();
    let _ = write!(&mut hh, "{:02}", clock.hour);
    let _ = write!(&mut mm, "{:02}", clock.minute);
    (hh, mm)
}

pub(super) fn format_percent(percent: u8, buf: &mut StackStr<8>) -> &str {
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

pub(super) fn device_label(slot: usize, buf: &mut StackStr<8>) -> &str {
    match slot {
        0 => buf.push_str("HMD"),
        1 => buf.push_str("左手"),
        2 => buf.push_str("右手"),
        3..=7 => {
            let _ = write!(buf, "T{}", slot - 2);
        }
        _ => {}
    }
    buf.as_str()
}

pub(super) fn format_toast(toast: WristToast, buf: &mut StackStr<128>) -> &str {
    match toast.kind {
        ToastKind::LowBattery { role, percent } => match role {
            DeviceRole::Hmd => {
                let _ = write!(buf, "HMD 残量低下 {percent}%");
            }
            DeviceRole::LeftController => {
                let _ = write!(buf, "左手 残量低下 {percent}%");
            }
            DeviceRole::RightController => {
                let _ = write!(buf, "右手 残量低下 {percent}%");
            }
            DeviceRole::Tracker(n) => {
                let _ = write!(buf, "T{} 残量低下 {percent}%", u16::from(n) + 1);
            }
        },
        ToastKind::Notice(msg) => buf.push_str(msg.as_str()),
    }
    buf.as_str()
}
