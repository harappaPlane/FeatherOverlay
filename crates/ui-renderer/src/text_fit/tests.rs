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
    let (out, w) = truncate_with_ellipsis(&mut fonts, ROLE, PX, "ABCDEFGHIJK", max_width, &mut buf);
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
    let (out, w) = truncate_with_ellipsis(&mut fonts, ROLE, PX, "ABCDEFGHIJK", max_width, &mut buf);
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
