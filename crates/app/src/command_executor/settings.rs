use domain::{MAX_MONITORS, ThemePalette};
use ui_renderer::{MonitorTileInfo, SettingsSnapshot, ThemeSwatch};

use super::CommandExecutor;
use super::dispatch::DispatchCtx;

pub const MAX_SETTINGS_SWATCHES: usize = 64;

impl CommandExecutor {
    /// Builds the settings snapshot and renders/uploads the settings panel with live preview.
    pub(super) fn redraw_settings(&mut self, ctx: &mut DispatchCtx<'_>) {
        let bundle = ctx.config_watcher.load_bundle();

        let mut swatches = [ThemeSwatch {
            name: "",
            panel_rgb: [0; 3],
            accent_rgb: [0; 3],
        }; MAX_SETTINGS_SWATCHES];
        let swatch_count = bundle.theme_swatches.len().min(MAX_SETTINGS_SWATCHES);
        for (slot, (name, panel, accent)) in swatches
            .iter_mut()
            .zip(bundle.theme_swatches.iter().take(MAX_SETTINGS_SWATCHES))
        {
            *slot = ThemeSwatch {
                name: name.as_str(),
                panel_rgb: *panel,
                accent_rgb: *accent,
            };
        }

        let mut monitors = [MonitorTileInfo {
            width: 0,
            height: 0,
            is_primary: false,
        }; MAX_MONITORS];
        let monitor_count = ctx.monitors.layout.monitors.len().min(MAX_MONITORS);
        for (slot, mon) in monitors
            .iter_mut()
            .zip(ctx.monitors.layout.monitors.iter().take(MAX_MONITORS))
        {
            *slot = MonitorTileInfo {
                width: mon.width,
                height: mon.height,
                is_primary: mon.is_primary,
            };
        }

        let preview_palette =
            ThemePalette::resolve(&bundle.active_theme_spec, &ctx.state.effective_config().ui);
        let snap = SettingsSnapshot {
            config: *ctx.state.effective_config(),
            state: ctx.state.settings,
            theme_swatches: &swatches[..swatch_count],
            blocked_apps: bundle.blocked_apps.as_ref(),
            monitors: &monitors[..monitor_count],
        };
        if !self.ui_bridge.render_and_upload_settings(
            ctx.capture_hub.d3d(),
            ctx.overlays,
            &snap,
            preview_palette,
        ) {
            log::warn!(
                "[overlay] settings panel render/upload failed; retry scheduled via backoff"
            );
        }
    }

    /// Selects a theme by catalog index, publishing and persisting the change asynchronously.
    pub(super) fn select_theme(&mut self, ctx: &mut DispatchCtx<'_>, index: usize) {
        let bundle = ctx.config_watcher.load_bundle();
        let cfg = *ctx.state.effective_config();
        let next = ctx.config_watcher.select_theme_by_index(index, cfg);
        if next == cfg && index >= bundle.theme_swatches.len() {
            log::warn!("[settings] select_theme ignored out-of-range index {index}");
        }
    }

    /// Removes a blocked notification app by index, publishing and persisting the change.
    pub(super) fn unblock_notification_app(&mut self, ctx: &mut DispatchCtx<'_>, index: usize) {
        if !ctx
            .config_watcher
            .unblock_notification_app(index, *ctx.state.effective_config())
        {
            log::warn!("[settings] unblock_notification_app ignored out-of-range index {index}");
        }
    }
}
