/// Returns `true` when any non-empty blocked pattern matches `app_name` or `aumid`.
///
/// Matching is a case-insensitive substring test; patterns are trimmed and
/// empty/whitespace-only patterns are ignored.
#[must_use]
pub fn is_app_blocked(app_name: &str, aumid: &str, blocked_apps: &[String]) -> bool {
    blocked_apps.iter().any(|raw_pattern| {
        let pattern = raw_pattern.trim();
        if pattern.is_empty() {
            return false;
        }
        contains_ignore_case(app_name, pattern) || contains_ignore_case(aumid, pattern)
    })
}

fn contains_ignore_case(haystack: &str, needle: &str) -> bool {
    let needle_lower = needle.to_lowercase();
    haystack.to_lowercase().contains(needle_lower.as_str())
}
