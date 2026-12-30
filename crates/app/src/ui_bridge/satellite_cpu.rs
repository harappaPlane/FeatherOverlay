use ui_renderer::{
    RenderOutput, WristBatteryRenderSnapshot, WristMediaRenderSnapshot, WristToastRenderSnapshot,
};

use super::UiBridge;

impl UiBridge {
    /// Renders the wrist media satellite on the CPU and returns premultiplied RGBA8 output.
    pub fn render_wrist_media_output(
        &mut self,
        snap: &WristMediaRenderSnapshot<'_>,
    ) -> RenderOutput<'_> {
        let palette = self.active_palette;
        self.wrist_media_renderer
            .render(snap, &palette, &mut self.fonts)
    }

    /// Renders the wrist battery satellite on the CPU and returns premultiplied RGBA8 output.
    pub fn render_wrist_battery_output(
        &mut self,
        snap: &WristBatteryRenderSnapshot,
    ) -> RenderOutput<'_> {
        let palette = self.active_palette;
        self.wrist_battery_renderer
            .render(snap, &palette, &mut self.fonts)
    }

    /// Renders the wrist toast satellite on the CPU and returns premultiplied RGBA8 output.
    pub fn render_wrist_toast_output(
        &mut self,
        snap: &WristToastRenderSnapshot<'_>,
    ) -> RenderOutput<'_> {
        let palette = self.active_palette;
        self.wrist_toast_renderer
            .render(snap, &palette, &mut self.fonts)
    }
}
