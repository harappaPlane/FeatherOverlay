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

#[cfg(test)]
mod tests {
    use super::*;

    const PX: f32 = 20.0;
    const ROLE: FontRole = FontRole::UiRegular;

    #[test]
    fn non_positive_or_non_finite_max_width_returns_empty() {
        let mut fonts = FontCache::new();
        for max_width in [0.0, -5.0, f32::NAN, f32::NEG_INFINITY, f32::INFINITY] {
            let mut buf = StackStr::<32>::new();
            let (out, w) =
                truncate_with_ellipsis(&mut fonts, ROLE, PX, "ABCDEFGHIJK", max_width, &mut buf);
            assert_eq!(out, "", "max_width={max_width}");
            assert_eq!(w, 0.0, "max_width={max_width}");
        }
    }

    #[test]
    fn short_text_fitting_returns_original() {
        let mut fonts = FontCache::new();
        let max_width = fonts.measure_text(ROLE, PX, "Hi") + 1.0;
        let mut buf = StackStr::<32>::new();
        let (out, w) = truncate_with_ellipsis(&mut fonts, ROLE, PX, "Hi", max_width, &mut buf);
        assert_eq!(out, "Hi");
        assert!(w > 0.0 && w <= max_width);
    }

    #[test]
    fn max_width_smaller_than_ellipsis_returns_empty() {
        let mut fonts = FontCache::new();
        let ellipsis_w = fonts.measure_text(ROLE, PX, "...");
        let max_width = ellipsis_w * 0.5;
        assert!(max_width > 0.0);
        let mut buf = StackStr::<32>::new();
        let (out, w) =
            truncate_with_ellipsis(&mut fonts, ROLE, PX, "ABCDEFGHIJK", max_width, &mut buf);
        assert_eq!(out, "");
        assert_eq!(w, 0.0);
    }

    #[test]
    fn max_width_equal_to_ellipsis_returns_ellipsis() {
        let mut fonts = FontCache::new();
        let ellipsis_w = fonts.measure_text(ROLE, PX, "...");
        let text = "ABCDEFGHIJK";
        assert!(fonts.measure_text(ROLE, PX, text) > ellipsis_w);
        let mut buf = StackStr::<32>::new();
        let (out, w) = truncate_with_ellipsis(&mut fonts, ROLE, PX, text, ellipsis_w, &mut buf);
        assert_eq!(out, "...");
        assert!(w > 0.0);
    }

    #[test]
    fn moderate_width_truncates_with_prefix_and_ellipsis() {
        let mut fonts = FontCache::new();
        let ellipsis_w = fonts.measure_text(ROLE, PX, "...");
        let max_width = ellipsis_w + fonts.measure_text(ROLE, PX, "AB") + 0.5;
        let text = "ABCDEFGHIJK";
        let mut buf = StackStr::<32>::new();
        let (out, w) = truncate_with_ellipsis(&mut fonts, ROLE, PX, text, max_width, &mut buf);
        assert!(out.starts_with('A'), "out={out}");
        assert!(out.ends_with("..."), "out={out}");
        assert!(out.len() < text.len(), "out={out}");
        assert!(w > 0.0 && w <= max_width, "w={w} max={max_width}");
    }

    #[test]
    fn multibyte_utf8_prefix_is_valid_with_ellipsis() {
        let mut fonts = FontCache::new();
        let ellipsis_w = fonts.measure_text(ROLE, PX, "...");
        let max_width = ellipsis_w + fonts.measure_text(ROLE, PX, "あい") + 0.5;
        let text = "あいうえおかきくけこ";
        let mut buf = StackStr::<32>::new();
        let (out, w) = truncate_with_ellipsis(&mut fonts, ROLE, PX, text, max_width, &mut buf);
        assert_eq!(out, "あい...");
        assert!(w > 0.0 && w <= max_width, "w={w} max={max_width}");
    }

    #[test]
    fn exact_budget_equality_keeps_prefix_char() {
        let mut fonts = FontCache::new();
        let ellipsis_w = fonts.measure_text(ROLE, PX, "...");
        let prefix = ["A", "AB", "ABC"]
            .into_iter()
            .find(|p| {
                let prefix_w = fonts.measure_text(ROLE, PX, p);
                let budget = ellipsis_w + prefix_w;
                (budget - ellipsis_w == prefix_w)
                    && fonts.measure_text(ROLE, PX, &format!("{p}...")) <= budget
            })
            .expect("a prefix preserving exact f32 budget equality");
        let prefix_w = fonts.measure_text(ROLE, PX, prefix);
        let max_width = ellipsis_w + prefix_w;
        let mut buf = StackStr::<32>::new();
        let (out, w) =
            truncate_with_ellipsis(&mut fonts, ROLE, PX, "ABCDEFGHIJK", max_width, &mut buf);
        assert_eq!(out, format!("{prefix}..."));
        assert!(w > 0.0 && w <= ellipsis_w + prefix_w);
    }

    #[test]
    fn buffer_capacity_boundary_uses_exact_fit_with_ellipsis() {
        let mut fonts = FontCache::new();
        let mut buf = StackStr::<6>::new();
        let max_w = fonts.measure_text(ROLE, PX, "abcdef...") + 1.0;
        let (out, out_w) =
            truncate_with_ellipsis(&mut fonts, ROLE, PX, "abcdefghijklmno", max_w, &mut buf);
        assert_eq!(out, "abc...");
        assert_eq!(out.len(), 6);
        assert!(out_w > 0.0 && out_w <= max_w, "out_w={out_w} max={max_w}");
    }
}
