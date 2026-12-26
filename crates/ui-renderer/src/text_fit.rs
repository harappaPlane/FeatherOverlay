use crate::wrist::text::StackStr;
use crate::{FontCache, FontRole};

/// Fits `text` into `max_width` pixels, appending `...` when truncation is needed.
pub(crate) fn truncate_with_ellipsis<'a, const N: usize>(
    fonts: &mut FontCache,
    role: FontRole,
    px: f32,
    text: &'a str,
    max_width: f32,
    buf: &'a mut StackStr<N>,
) -> (&'a str, f32) {
    if !max_width.is_finite() || max_width <= 0.0 {
        return ("", 0.0);
    }
    let full_w = fonts.measure_text(role, px, text);
    if full_w <= max_width {
        return (text, full_w);
    }
    let ellipsis = "...";
    let ellipsis_w = fonts.measure_text(role, px, ellipsis);
    if ellipsis_w > max_width {
        return ("", 0.0);
    }
    let budget = max_width - ellipsis_w;
    let mut end = 0usize;
    for (idx, ch) in text.char_indices() {
        let next_end = idx + ch.len_utf8();
        if next_end + ellipsis.len() > N {
            break;
        }
        if fonts.measure_text(role, px, &text[..next_end]) > budget {
            break;
        }
        end = next_end;
    }
    buf.push_str(&text[..end]);
    buf.push_str(ellipsis);
    let out = buf.as_str();
    let final_w = fonts.measure_text(role, px, out);
    (out, final_w)
}
