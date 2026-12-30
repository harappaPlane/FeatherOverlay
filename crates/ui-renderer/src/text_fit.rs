use core::fmt::Write as _;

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

/// Copies `text` into `buf`, truncating with `...` to fit both width and capacity.
fn copy_truncated<const N: usize>(
    fonts: &mut FontCache,
    role: FontRole,
    px: f32,
    text: &str,
    max_width: f32,
    buf: &mut StackStr<N>,
) -> bool {
    if !max_width.is_finite() || max_width <= 0.0 || N == 0 {
        return false;
    }
    let full_w = fonts.measure_text(role, px, text);
    if full_w <= max_width && text.len() <= N {
        let _ = buf.write_str(text);
        return true;
    }
    let ellipsis = "...";
    let ellipsis_w = fonts.measure_text(role, px, ellipsis);
    if ellipsis_w > max_width || N < ellipsis.len() {
        return false;
    }
    let budget = max_width - ellipsis_w;
    let max_prefix = N - ellipsis.len();
    let mut end = 0usize;
    for (idx, ch) in text.char_indices() {
        let next = idx + ch.len_utf8();
        if next > max_prefix || fonts.measure_text(role, px, &text[..next]) > budget {
            break;
        }
        end = next;
    }
    let _ = buf.write_str(&text[..end]);
    let _ = buf.write_str(ellipsis);
    true
}

fn is_ascii_space(ch: char) -> bool {
    ch.is_ascii_whitespace()
}

/// Wraps `text` into at most two lines fitting `max_width`, appending `...`
/// on the second line when truncated (zero heap allocations).
pub(crate) fn wrap_two_lines_with_ellipsis<'a, const N: usize>(
    fonts: &mut FontCache,
    role: FontRole,
    px: f32,
    text: &str,
    max_width: f32,
    line1: &'a mut StackStr<N>,
    line2: &'a mut StackStr<N>,
) -> (&'a str, &'a str) {
    if !max_width.is_finite() || max_width <= 0.0 || N == 0 || text.is_empty() {
        return ("", "");
    }
    let mut fit_end = 0usize;
    for (idx, ch) in text.char_indices() {
        let next = idx + ch.len_utf8();
        if fonts.measure_text(role, px, &text[..next]) > max_width {
            break;
        }
        fit_end = next;
    }
    if fit_end == 0 {
        copy_truncated(fonts, role, px, text, max_width, line1);
        return (line1.as_str(), "");
    }
    if fit_end == text.len() {
        if text.len() <= N {
            let _ = line1.write_str(text);
            return (line1.as_str(), "");
        }
        copy_truncated(fonts, role, px, text, max_width, line1);
        return (line1.as_str(), "");
    }
    let (head, rest_start) = match text[..fit_end].rfind(is_ascii_space) {
        Some(ws) => {
            let candidate = text[..ws].trim_end_matches(is_ascii_space);
            if candidate.is_empty() {
                (&text[..fit_end], fit_end)
            } else {
                (candidate, ws)
            }
        }
        None => (&text[..fit_end], fit_end),
    };
    if head.len() > N {
        copy_truncated(fonts, role, px, text, max_width, line1);
        return (line1.as_str(), "");
    }
    let _ = line1.write_str(head);
    let rest = text[rest_start..].trim_start_matches(is_ascii_space);
    if rest.is_empty() {
        return (line1.as_str(), "");
    }
    if rest.len() <= N && fonts.measure_text(role, px, rest) <= max_width {
        let _ = line2.write_str(rest);
    } else {
        copy_truncated(fonts, role, px, rest, max_width, line2);
    }
    (line1.as_str(), line2.as_str())
}

#[cfg(test)]
mod tests;
