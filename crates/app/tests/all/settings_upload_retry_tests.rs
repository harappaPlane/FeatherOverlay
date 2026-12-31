//! Regression tests for settings upload failure invalidation and retry behavior.

use app::runtime::{UI_REBUILD_BACKOFF_MS, UiRebuildBackoff};
use app::{ThemeCatalog, UiBridge};
use domain::{AppConfig, SettingsCategory, SettingsState, ThemePalette, UiConfig};
use ui_renderer::{DirtyRect, MonitorTileInfo, SettingsSnapshot, ThemeSwatch};

const SETTINGS_WIDTH: u32 = 1024;
const SETTINGS_HEIGHT: u32 = 728;

fn builtin_swatches(catalog: &ThemeCatalog) -> Vec<ThemeSwatch<'static>> {
    let raw = catalog.theme_swatches();
    assert_eq!(raw.len(), 4, "expected four built-in theme swatches");
    let names: Vec<&'static str> = raw
        .iter()
        .map(|(name, _, _)| match name.as_str() {
            "charcoal" => "charcoal",
            "paper" => "paper",
            "stone" => "stone",
            "midnight" => "midnight",
            other => panic!("unexpected built-in theme name {other}"),
        })
        .collect();
    raw.iter()
        .zip(names)
        .map(|((_, panel, accent), name)| ThemeSwatch {
            name,
            panel_rgb: *panel,
            accent_rgb: *accent,
        })
        .collect()
}

fn settings_snapshot<'a>(
    swatches: &'a [ThemeSwatch<'a>],
    blocked_apps: &'a [String],
    monitors: &'a [MonitorTileInfo],
) -> SettingsSnapshot<'a> {
    SettingsSnapshot {
        config: AppConfig::default(),
        state: SettingsState {
            visible: true,
            active_category: SettingsCategory::Ui,
            theme_count: swatches.len(),
            blocked_apps_count: blocked_apps.len(),
            ..SettingsState::default()
        },
        theme_swatches: swatches,
        blocked_apps,
        monitors,
    }
}

#[test]
fn settings_upload_failure_invalidates_and_retries_full_redraw_with_backoff() {
    let catalogue = ThemeCatalog::builtin();
    let swatches = builtin_swatches(&catalogue);
    let blocked_apps: Vec<String> = Vec::new();
    let monitors = [MonitorTileInfo {
        width: 1920,
        height: 1080,
        is_primary: true,
    }];
    let mut snap = settings_snapshot(&swatches, &blocked_apps, &monitors);
    let palette: ThemePalette = ThemePalette::default_charcoal(&UiConfig::default());
    let mut bridge = UiBridge::new(palette, 0);
    let full = DirtyRect::full(SETTINGS_WIDTH, SETTINGS_HEIGHT);

    // 1-2. First render uploads the full panel and clears any failure state.
    let mut seen: Vec<DirtyRect> = Vec::new();
    let mut upload_calls = 0usize;
    let ok = bridge.render_settings_with_uploader(&snap, palette, |out| {
        upload_calls += 1;
        seen.push(out.dirty);
        true
    });
    assert!(ok, "initial render/upload must succeed");
    assert_eq!(upload_calls, 1);
    assert_eq!(seen, vec![full]);
    assert!(!bridge.settings_upload_failed());

    // 3. Identical snapshot is served from the render cache without uploading.
    let ok = bridge.render_settings_with_uploader(&snap, palette, |out| {
        upload_calls += 1;
        seen.push(out.dirty);
        true
    });
    assert!(ok, "cached render must report success");
    assert_eq!(upload_calls, 1, "identical snapshot must not upload");
    assert_eq!(seen.len(), 1);
    assert!(!bridge.settings_upload_failed());

    // 4. A state change followed by an upload failure invalidates the cache.
    snap.state.active_category = SettingsCategory::Display;
    let ok = bridge.render_settings_with_uploader(&snap, palette, |out| {
        upload_calls += 1;
        seen.push(out.dirty);
        false
    });
    assert!(!ok, "failed upload must be reported as failure");
    assert_eq!(upload_calls, 2, "changed snapshot must attempt one upload");
    assert!(bridge.settings_upload_failed());
    assert!(bridge.settings_needs_retry());

    // 5. Backoff throttles immediate retries, then an identical retry succeeds
    //    only because failure invalidated the renderer into a full redraw.
    let mut backoff = UiRebuildBackoff::new();
    assert!(backoff.record_failure(0), "first failure must be logged");
    assert!(
        !backoff.should_attempt(50),
        "retry must be throttled between frames"
    );
    assert!(!backoff.should_attempt(UI_REBUILD_BACKOFF_MS - 1));
    let now_ms = UI_REBUILD_BACKOFF_MS;
    assert!(
        backoff.should_attempt(now_ms),
        "retry must be permitted once backoff elapses"
    );

    let ok = bridge.render_settings_with_uploader(&snap, palette, |out| {
        upload_calls += 1;
        seen.push(out.dirty);
        true
    });
    assert!(ok, "retry upload must succeed");
    assert_eq!(upload_calls, 3);
    assert_eq!(
        seen.last(),
        Some(&full),
        "retry of an identical failed snapshot must redraw the full panel"
    );
    assert!(!bridge.settings_upload_failed());
    backoff.reset();

    // 6. After the successful retry, cache dedup is restored cleanly.
    let ok = bridge.render_settings_with_uploader(&snap, palette, |out| {
        upload_calls += 1;
        seen.push(out.dirty);
        true
    });
    assert!(ok, "cached render after retry must report success");
    assert_eq!(
        upload_calls, 3,
        "identical snapshot after retry must not upload"
    );
    assert!(!bridge.settings_upload_failed());
}
