use domain::{SettingsHitTarget, SettingsState, ThemePalette};

use super::SettingsSnapshot;
use super::diff_config;

pub(super) struct Key(pub(super) u64);

impl Key {
    fn new() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }

    pub(super) fn u8(&mut self, value: u8) {
        self.0 ^= u64::from(value);
        self.0 = self.0.wrapping_mul(0x0000_0100_0000_01b3);
    }

    pub(super) fn u32(&mut self, value: u32) {
        for byte in value.to_le_bytes() {
            self.u8(byte);
        }
    }

    pub(super) fn u64(&mut self, value: u64) {
        for byte in value.to_le_bytes() {
            self.u8(byte);
        }
    }

    pub(super) fn bool(&mut self, value: bool) {
        self.u8(u8::from(value));
    }

    pub(super) fn f32(&mut self, value: f32) {
        let bits = if value.is_nan() {
            f32::NAN.to_bits()
        } else if value == 0.0 {
            0.0f32.to_bits()
        } else {
            value.to_bits()
        };
        self.u32(bits);
    }

    pub(super) fn str(&mut self, value: &str) {
        self.u64(value.len() as u64);
        for byte in value.as_bytes() {
            self.u8(*byte);
        }
    }

    fn rgba(&mut self, value: domain::Rgba8) {
        for byte in value.0 {
            self.u8(byte);
        }
    }

    fn hit_target(&mut self, target: Option<SettingsHitTarget>) {
        match target {
            None => self.u8(0),
            Some(target) => {
                self.u8(1);
                match target {
                    SettingsHitTarget::Category(c) => {
                        self.u8(0);
                        self.u8(c as u8);
                    }
                    SettingsHitTarget::ThemeTile(i) => {
                        self.u8(1);
                        self.u32(i as u32);
                    }
                    SettingsHitTarget::MonitorTile(i) => {
                        self.u8(2);
                        self.u32(i as u32);
                    }
                    SettingsHitTarget::Toggle(id) => {
                        self.u8(3);
                        self.u8(id as u8);
                    }
                    SettingsHitTarget::Segment(id, idx) => {
                        self.u8(4);
                        self.u8(id as u8);
                        self.u8(idx);
                    }
                    SettingsHitTarget::Slider(id) => {
                        self.u8(5);
                        self.u8(id as u8);
                    }
                    SettingsHitTarget::UnblockApp(i) => {
                        self.u8(6);
                        self.u32(i as u32);
                    }
                    SettingsHitTarget::ResetCategory(c) => {
                        self.u8(7);
                        self.u8(c as u8);
                    }
                    SettingsHitTarget::CloseButton => self.u8(8),
                    SettingsHitTarget::GrabBar => self.u8(9),
                }
            }
        }
    }
}

fn hash_state(k: &mut Key, st: &SettingsState) {
    k.bool(st.visible);
    k.bool(st.pending_show);
    k.bool(st.has_pose);
    for value in st.pose.to_cols_array() {
        k.f32(value);
    }
    k.f32(st.width_meters);
    k.u8(st.active_category as u8);
    k.f32(st.scroll_offset);
    k.hit_target(st.hovered);
    k.hit_target(st.pressed);
    match st.active_slider {
        None => k.u8(0),
        Some(id) => {
            k.u8(1);
            k.u8(id as u8);
        }
    }
    k.bool(st.slider_dirty);
    k.u64(st.theme_count as u64);
    k.u64(st.blocked_apps_count as u64);
    k.bool(st.dirty);
}

fn hash_palette(k: &mut Key, p: &ThemePalette) {
    k.rgba(p.panel_bg);
    k.rgba(p.surface);
    k.rgba(p.surface_muted);
    k.rgba(p.surface_hover);
    k.rgba(p.surface_pressed);
    k.rgba(p.border);
    k.rgba(p.border_hover);
    k.rgba(p.text_primary);
    k.rgba(p.text_secondary);
    k.rgba(p.accent);
    k.rgba(p.accent_text);
    k.rgba(p.warning);
    k.rgba(p.danger);
    k.rgba(p.laser);
    k.rgba(p.charging);
    k.rgba(p.glass_sheen_top);
    k.rgba(p.glass_sheen_bottom);
    k.rgba(p.glass_edge_top);
    k.rgba(p.glass_edge_bottom);
    k.rgba(p.text_shadow);
}

/// Computes a deterministic render key over the full settings snapshot and palette.
pub(super) fn state_key(snap: &SettingsSnapshot<'_>, palette: &ThemePalette) -> u64 {
    let mut k = Key::new();
    diff_config::hash_config(&mut k, snap);
    hash_state(&mut k, &snap.state);
    hash_palette(&mut k, palette);
    k.u64(snap.theme_swatches.len() as u64);
    for sw in snap.theme_swatches {
        k.str(sw.name);
        for byte in sw.panel_rgb.iter().chain(sw.accent_rgb.iter()) {
            k.u8(*byte);
        }
    }
    k.u64(snap.blocked_apps.len() as u64);
    for app in snap.blocked_apps {
        k.str(app);
    }
    k.u64(snap.monitors.len() as u64);
    for m in snap.monitors {
        k.u32(m.width as u32);
        k.u32(m.height as u32);
        k.bool(m.is_primary);
    }
    k.0
}
