use crate::common;

use common::palette_with;
use common::premul_ok;
use common::wrist_support::{WIDTH, changed_in, changed_outside, clock, render_frame, snapshot};
use domain::{
    QUICK_SETTINGS_BUTTONS, QUICK_SETTINGS_ROW_HEIGHT, QUICK_SETTINGS_ROW_STRIDE,
    QUICK_SETTINGS_ROW_Y_START, WristButtonAction, WristView, button_px_rect,
};
use ui_renderer::{DirtyRect, FontCache, WristRenderer};

fn quick_row_five_rect() -> (u32, u32, u32, u32) {
    let y = QUICK_SETTINGS_ROW_Y_START + 5 * QUICK_SETTINGS_ROW_STRIDE;
    (16, y, WIDTH - 32, QUICK_SETTINGS_ROW_HEIGHT)
}

fn block_vr_input_button_rect() -> (u32, u32, u32, u32) {
    let def = QUICK_SETTINGS_BUTTONS
        .iter()
        .find(|d| d.action == WristButtonAction::ToggleBlockVrInput)
        .expect("quick settings must include ToggleBlockVrInput");
    button_px_rect(def)
}

#[test]
fn quick_settings_block_vr_input_render_changes_row_five_pixels() {
    let row5 = quick_row_five_rect();
    assert_eq!(row5, (16, 388, 480, 52));
    let target = block_vr_input_button_rect();
    let palette = palette_with("charcoal", false, 1.0);
    let mut renderer = WristRenderer::new();
    let mut fonts = FontCache::new();
    let mut snap = snapshot(WristView::QuickSettings, clock(12, 34));

    let (base, _) = render_frame(&mut renderer, &snap, &palette, &mut fonts);
    snap.block_vr_input = true;
    let (enabled, _) = render_frame(&mut renderer, &snap, &palette, &mut fonts);
    assert!(changed_in(&base, &enabled, row5) > 0, "row 5 unchanged");
    assert!(
        changed_in(&base, &enabled, target) > 0,
        "toggle button unchanged"
    );
    assert_eq!(
        changed_outside(&base, &enabled, row5),
        0,
        "row 5 toggle leaked outside row 5"
    );
    assert!(premul_ok(&enabled));

    snap.block_vr_input = false;
    let (disabled, _) = render_frame(&mut renderer, &snap, &palette, &mut fonts);
    assert_eq!(disabled, base, "toggling back must restore exact pixels");
}

#[test]
fn quick_settings_block_vr_input_and_toggle_states_diff_only_row_five() {
    let row5 = quick_row_five_rect();
    let target = block_vr_input_button_rect();
    let row5_dirty = DirtyRect::from_tuple(row5);
    let palette = palette_with("charcoal", false, 1.0);
    let mut renderer = WristRenderer::new();
    let mut fonts = FontCache::new();
    let mut snap = snapshot(WristView::QuickSettings, clock(12, 34));

    let (base, dirty) = render_frame(&mut renderer, &snap, &palette, &mut fonts);
    assert_eq!(dirty, DirtyRect::full(512, 544));
    let mut renders = 1u64;
    let mut prev = base.clone();

    for cycle in 0..3 {
        snap.block_vr_input = true;
        let (frame, dirty) = render_frame(&mut renderer, &snap, &palette, &mut fonts);
        assert_eq!(dirty, row5_dirty, "cycle {cycle} block_vr_input=true dirty");
        assert!(changed_in(&prev, &frame, target) > 0);
        assert_eq!(changed_outside(&prev, &frame, row5), 0);
        prev = frame;
        renders += 1;

        snap.hovered = Some(WristButtonAction::ToggleBlockVrInput);
        let (frame, dirty) = render_frame(&mut renderer, &snap, &palette, &mut fonts);
        assert_eq!(dirty, row5_dirty, "cycle {cycle} hover dirty");
        assert!(changed_in(&prev, &frame, target) > 0);
        assert_eq!(changed_outside(&prev, &frame, row5), 0);
        prev = frame;
        renders += 1;

        snap.pressed = Some(WristButtonAction::ToggleBlockVrInput);
        let (frame, dirty) = render_frame(&mut renderer, &snap, &palette, &mut fonts);
        assert_eq!(dirty, row5_dirty, "cycle {cycle} press dirty");
        assert!(changed_in(&prev, &frame, target) > 0);
        assert_eq!(changed_outside(&prev, &frame, row5), 0);
        prev = frame;
        renders += 1;

        snap.hovered = None;
        snap.pressed = None;
        let (frame, dirty) = render_frame(&mut renderer, &snap, &palette, &mut fonts);
        assert_eq!(dirty, row5_dirty, "cycle {cycle} release dirty");
        assert!(changed_in(&prev, &frame, target) > 0);
        assert_eq!(changed_outside(&prev, &frame, row5), 0);
        prev = frame;
        renders += 1;

        snap.block_vr_input = false;
        let (frame, dirty) = render_frame(&mut renderer, &snap, &palette, &mut fonts);
        assert_eq!(
            dirty, row5_dirty,
            "cycle {cycle} block_vr_input=false dirty"
        );
        assert!(changed_in(&prev, &frame, target) > 0);
        assert_eq!(changed_outside(&prev, &frame, row5), 0);
        assert_eq!(frame, base, "cycle {cycle} alpha accumulation drift");
        prev = frame;
        renders += 1;
    }
    assert_eq!(renderer.render_count(), renders);
}
