/// Packed 8-bit RGBA color.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Rgba8(pub [u8; 4]);

impl Rgba8 {
    /// Creates a color from channel components.
    #[must_use]
    pub const fn new(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self([r, g, b, a])
    }

    /// Returns the red channel.
    #[must_use]
    pub const fn r(self) -> u8 {
        self.0[0]
    }

    /// Returns the green channel.
    #[must_use]
    pub const fn g(self) -> u8 {
        self.0[1]
    }

    /// Returns the blue channel.
    #[must_use]
    pub const fn b(self) -> u8 {
        self.0[2]
    }

    /// Returns the alpha channel.
    #[must_use]
    pub const fn a(self) -> u8 {
        self.0[3]
    }

    /// Returns this color with alpha replaced by `a`.
    #[must_use]
    pub const fn with_alpha(self, a: u8) -> Self {
        Self([self.0[0], self.0[1], self.0[2], a])
    }

    /// Parses `#RRGGBB` or `#RRGGBBAA` (trimmed, case-insensitive hex).
    #[must_use]
    pub fn parse_hex(s: &str) -> Option<Self> {
        let hex = s.trim().strip_prefix('#')?;
        if (hex.len() != 6 && hex.len() != 8) || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let byte = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok();
        let rgb = [byte(0)?, byte(2)?, byte(4)?];
        let a = if hex.len() == 8 { byte(6)? } else { 0xFF };
        Some(Self([rgb[0], rgb[1], rgb[2], a]))
    }

    /// Returns sRGB-linearized relative luminance in `0.0..=1.0`.
    #[must_use]
    pub fn relative_luminance(self) -> f32 {
        fn linearize(v: u8) -> f32 {
            let s = f32::from(v) / 255.0;
            if s <= 0.04045 {
                s / 12.92
            } else {
                ((s + 0.055) / 1.055).powf(2.4)
            }
        }
        0.2126 * linearize(self.r()) + 0.7152 * linearize(self.g()) + 0.0722 * linearize(self.b())
    }

    /// Returns `true` when the relative luminance is at least `0.5`.
    #[must_use]
    pub fn is_light(self) -> bool {
        self.relative_luminance() >= 0.5
    }
}
