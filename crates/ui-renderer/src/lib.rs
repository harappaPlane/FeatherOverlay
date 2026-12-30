//! CPU 2D UI rendering primitives for FeatherOverlay (`tiny-skia` + `fontdue`).
//!
//! This crate has no Windows, OpenVR, or I/O dependencies so UI rendering can be
//! tested offscreen without a GPU or SteamVR runtime.

pub mod desktop_bar;
pub mod font_cache;
pub mod glass;
pub mod i18n;
pub mod icons;
pub mod keyboard;
pub mod media;
pub mod settings;
mod text_fit;
pub mod wrist;
pub mod wrist_battery;
pub mod wrist_toast;

pub use desktop_bar::{DesktopBarRenderSnapshot, DesktopBarRenderer};
pub use font_cache::{FontCache, FontRole};
pub use glass::{GlassSurface, RectF, copy_rect_raw};
pub use i18n::{SettingsStrings, UiStrings, strings};
pub use icons::{ALL_ICONS, IconId, PathCmd, icon_commands};
pub use keyboard::KeyboardRenderer;
pub use media::{WristMediaRenderSnapshot, WristMediaRenderer};
pub use settings::{MonitorTileInfo, SettingsRenderer, SettingsSnapshot, ThemeSwatch};
pub use wrist::{WristRenderSnapshot, WristRenderer};
pub use wrist_battery::{WristBatteryRenderSnapshot, WristBatteryRenderer};
pub use wrist_toast::{ToastCardContent, WristToastRenderSnapshot, WristToastRenderer};

/// Unsigned pixel rectangle used for differential texture uploads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DirtyRect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

impl DirtyRect {
    /// Creates a dirty rectangle from origin and dimensions.
    #[must_use]
    pub const fn new(x: u32, y: u32, width: u32, height: u32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Creates a dirty rectangle from a `(x, y, width, height)` pixel tuple.
    #[must_use]
    pub const fn from_tuple((x, y, width, height): (u32, u32, u32, u32)) -> Self {
        Self::new(x, y, width, height)
    }

    /// Creates a full-surface dirty rectangle covering `width x height`.
    #[must_use]
    pub const fn full(width: u32, height: u32) -> Self {
        Self::new(0, 0, width, height)
    }

    /// Returns the bounding-box union of two dirty rectangles.
    #[must_use]
    pub const fn union(self, other: Self) -> Self {
        if self.is_empty() {
            return other;
        }
        if other.is_empty() {
            return self;
        }
        let x0 = if self.x < other.x { self.x } else { other.x };
        let y0 = if self.y < other.y { self.y } else { other.y };
        let s_right = self.x.saturating_add(self.width);
        let o_right = other.x.saturating_add(other.width);
        let x1 = if s_right > o_right { s_right } else { o_right };
        let s_bottom = self.y.saturating_add(self.height);
        let o_bottom = other.y.saturating_add(other.height);
        let y1 = if s_bottom > o_bottom {
            s_bottom
        } else {
            o_bottom
        };
        Self::new(x0, y0, x1.saturating_sub(x0), y1.saturating_sub(y0))
    }

    /// Returns `true` when the rectangle covers zero pixels.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.width == 0 || self.height == 0
    }

    /// Expands by `margin` on all 4 sides and clamps to `[0..max_w, 0..max_h]`.
    #[must_use]
    pub fn with_margin(self, margin: u32, max_w: u32, max_h: u32) -> Self {
        if self.is_empty() {
            return Self::empty();
        }
        let m = i64::from(margin);
        let max_x = i64::from(max_w);
        let max_y = i64::from(max_h);
        let x0 = (i64::from(self.x) - m).clamp(0, max_x);
        let y0 = (i64::from(self.y) - m).clamp(0, max_y);
        let x1 = (i64::from(self.x) + i64::from(self.width) + m).clamp(0, max_x);
        let y1 = (i64::from(self.y) + i64::from(self.height) + m).clamp(0, max_y);
        let width = (x1 - x0) as u32;
        let height = (y1 - y0) as u32;
        if width == 0 || height == 0 {
            return Self::empty();
        }
        Self::new(x0 as u32, y0 as u32, width, height)
    }

    /// Clamps `self` to `[0..max_w, 0..max_h]`, returning an empty rect if outside.
    #[must_use]
    pub fn clamp_to(self, max_w: u32, max_h: u32) -> Self {
        if self.is_empty() || max_w == 0 || max_h == 0 || self.x >= max_w || self.y >= max_h {
            return Self::empty();
        }
        let right = self.x.saturating_add(self.width).min(max_w);
        let bottom = self.y.saturating_add(self.height).min(max_h);
        Self::new(
            self.x,
            self.y,
            right.saturating_sub(self.x),
            bottom.saturating_sub(self.y),
        )
    }

    const fn empty() -> Self {
        Self::new(0, 0, 0, 0)
    }
}

/// Borrowed premultiplied RGBA8 output surface plus its dirty region.
#[derive(Debug, Clone, Copy)]
pub struct RenderOutput<'a> {
    pub pixels_rgba_pm: &'a [u8],
    pub width: u32,
    pub height: u32,
    pub dirty: DirtyRect,
}
