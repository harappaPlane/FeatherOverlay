use tiny_skia::{FillRule, Mask, Pixmap, PixmapPaint, Transform};

use super::{GlassSurface, RectF, rounded_rect_path};

impl GlassSurface {
    /// Blits a premultiplied RGBA8 image clipped to a rounded rectangle into the work buffer.
    ///
    /// `rgba_pm` must be exactly `width * height * 4` bytes for an integer-sized `rect`.
    pub fn draw_image_rgba_pm(&mut self, rect: RectF, radius: f32, rgba_pm: &[u8]) {
        if !rect.is_valid() || !radius.is_finite() {
            return;
        }
        let width = rect.width.round();
        let height = rect.height.round();
        if width <= 0.0
            || height <= 0.0
            || (rect.width - width).abs() > 1e-5
            || (rect.height - height).abs() > 1e-5
        {
            return;
        }
        let (w, h) = (width as u32, height as u32);
        let Some(expected) = (w as usize)
            .checked_mul(h as usize)
            .and_then(|pixels| pixels.checked_mul(4))
        else {
            return;
        };
        if rgba_pm.len() != expected {
            return;
        }
        let Some(mut image) = Pixmap::new(w, h) else {
            return;
        };
        image.data_mut().copy_from_slice(rgba_pm);
        let Some(sk_rect) = rect.to_skia() else {
            return;
        };
        let Some(path) = rounded_rect_path(sk_rect, radius.max(0.0)) else {
            return;
        };
        let Some(mut mask) = Mask::new(self.work.width(), self.work.height()) else {
            return;
        };
        mask.fill_path(&path, FillRule::Winding, true, Transform::identity());
        self.work.draw_pixmap(
            rect.x.round() as i32,
            rect.y.round() as i32,
            image.as_ref(),
            &PixmapPaint::default(),
            Transform::identity(),
            Some(&mask),
        );
    }
}
