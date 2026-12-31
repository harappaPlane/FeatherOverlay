use domain::Rgba8;
use tiny_skia::{Color, Path, PathBuilder, Pixmap, Rect};

use crate::{DirtyRect, RenderOutput};

mod artwork;
mod panel;
mod shapes;

const CORNER_KAPPA: f32 = 0.552_284_8;

/// Floating-point pixel rectangle (origin at top-left).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RectF {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl RectF {
    /// Creates a rectangle from origin and dimensions.
    #[must_use]
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub(super) fn is_valid(self) -> bool {
        self.x.is_finite()
            && self.y.is_finite()
            && self.width.is_finite()
            && self.height.is_finite()
            && self.width > 0.0
            && self.height > 0.0
    }

    pub(super) fn to_skia(self) -> Option<Rect> {
        Rect::from_xywh(self.x, self.y, self.width, self.height)
    }
}

pub(super) fn to_color(c: Rgba8) -> Color {
    Color::from_rgba8(c.r(), c.g(), c.b(), c.a())
}

pub(super) fn rounded_rect_path(rect: Rect, radius: f32) -> Option<Path> {
    let r = radius.clamp(0.0, rect.width().min(rect.height()) * 0.5);
    if r <= 0.0 {
        return Some(PathBuilder::from_rect(rect));
    }
    let (x0, y0, x1, y1) = (rect.left(), rect.top(), rect.right(), rect.bottom());
    let k = r * (1.0 - CORNER_KAPPA);
    let mut pb = PathBuilder::new();
    pb.move_to(x0 + r, y0);
    pb.line_to(x1 - r, y0);
    pb.cubic_to(x1 - k, y0, x1, y0 + k, x1, y0 + r);
    pb.line_to(x1, y1 - r);
    pb.cubic_to(x1, y1 - k, x1 - k, y1, x1 - r, y1);
    pb.line_to(x0 + r, y1);
    pb.cubic_to(x0 + k, y1, x0, y1 - k, x0, y1 - r);
    pb.line_to(x0, y0 + r);
    pb.cubic_to(x0, y0 + k, x0 + k, y0, x0 + r, y0);
    pb.close();
    pb.finish()
}

/// Copies `dirty` bytes row-by-row from `src` to `dst` using a raw pixel copy.
///
/// Both buffers must contain full `width * height * 4` premultiplied RGBA8 frames.
pub fn copy_rect_raw(src: &[u8], dst: &mut [u8], width: u32, height: u32, dirty: DirtyRect) {
    let Some(total) = (width as usize)
        .checked_mul(height as usize)
        .and_then(|pixels| pixels.checked_mul(4))
    else {
        return;
    };
    if width == 0 || height == 0 || src.len() < total || dst.len() < total {
        return;
    }
    let dirty = dirty.clamp_to(width, height);
    if dirty.is_empty() {
        return;
    }
    let stride = width as usize * 4;
    let row_bytes = dirty.width as usize * 4;
    for row in dirty.y..dirty.y + dirty.height {
        let start = row as usize * stride + dirty.x as usize * 4;
        let end = start + row_bytes;
        dst[start..end].copy_from_slice(&src[start..end]);
    }
}

/// Double-buffered premultiplied RGBA8 glass surface for incremental UI redraws.
pub struct GlassSurface {
    base: Pixmap,
    work: Pixmap,
}

impl GlassSurface {
    /// Allocates `width x height` base and work pixmaps.
    #[must_use]
    pub fn new(width: u32, height: u32) -> Option<Self> {
        if width == 0 || height == 0 {
            return None;
        }
        Some(Self {
            base: Pixmap::new(width, height)?,
            work: Pixmap::new(width, height)?,
        })
    }

    /// Returns the surface width in pixels.
    #[must_use]
    pub fn width(&self) -> u32 {
        self.base.width()
    }

    /// Returns the surface height in pixels.
    #[must_use]
    pub fn height(&self) -> u32 {
        self.base.height()
    }

    /// Clears the cached static base layer to fully transparent.
    pub fn clear_base(&mut self) {
        self.base.fill(Color::TRANSPARENT);
    }

    /// Replaces the work buffer with an exact raw copy of the base buffer.
    pub fn reset_work_from_base(&mut self) {
        self.work.data_mut().copy_from_slice(self.base.data());
    }

    /// Restores `dirty` from the cached base buffer using a raw pixel copy.
    pub fn restore_rect_from_base(&mut self, dirty: DirtyRect) {
        let (w, h) = (self.width(), self.height());
        copy_rect_raw(self.base.data(), self.work.data_mut(), w, h, dirty);
    }

    /// Returns the work buffer with `dirty` clamped to the surface bounds.
    #[must_use]
    pub fn output(&self, dirty: DirtyRect) -> RenderOutput<'_> {
        let (width, height) = (self.width(), self.height());
        RenderOutput {
            pixels_rgba_pm: self.work.data(),
            width,
            height,
            dirty: dirty.clamp_to(width, height),
        }
    }

    /// Returns the cached base layer as premultiplied RGBA8 pixels.
    #[must_use]
    pub fn base_pixels_rgba_pm(&self) -> &[u8] {
        self.base.data()
    }

    /// Returns the mutable work pixmap for direct `tiny-skia` drawing.
    pub(crate) fn work_pixmap_mut(&mut self) -> &mut Pixmap {
        &mut self.work
    }
}
