use app::{UiBridge, ui_submit_bit};
use domain::{OverlayId, ThemePalette, UiConfig};

#[test]
fn ui_submit_bit_assigns_unique_single_bits_for_all_ui_overlays() {
    let ui_overlays = [
        OverlayId::Keyboard,
        OverlayId::Wrist,
        OverlayId::WristMedia,
        OverlayId::WristBattery,
        OverlayId::WristToast,
        OverlayId::DesktopBar(0),
        OverlayId::DesktopBar(1),
        OverlayId::DesktopBar(2),
        OverlayId::DesktopBar(3),
        OverlayId::DesktopBar(4),
        OverlayId::DesktopBar(5),
        OverlayId::DesktopBar(6),
        OverlayId::DesktopBar(7),
        OverlayId::Settings,
    ];

    let mut seen = 0u32;
    for id in ui_overlays {
        let bit = ui_submit_bit(id).unwrap_or_else(|| panic!("expected bit for {id:?}"));
        assert_eq!(bit.count_ones(), 1, "expected single bit for {id:?}");
        assert_eq!(seen & bit, 0, "duplicate bit for {id:?}");
        seen |= bit;
    }
    assert_eq!(seen.count_ones(), 14);
    assert_eq!(ui_submit_bit(OverlayId::Settings), Some(1 << 13));

    assert_eq!(ui_submit_bit(OverlayId::Desktop(0)), None);
    assert_eq!(ui_submit_bit(OverlayId::DesktopBar(8)), None);
    assert_eq!(ui_submit_bit(OverlayId::DesktopBar(255)), None);
}

#[test]
fn ui_bridge_batch_lifecycle_resets_mask_on_begin_and_release() {
    let mut bridge = UiBridge::new(ThemePalette::default_charcoal(&UiConfig::default()), 0);
    assert_eq!(bridge.pending_submit_mask(), 0);

    bridge.begin_upload_batch();
    assert_eq!(bridge.pending_submit_mask(), 0);

    bridge.release_textures();
    assert_eq!(bridge.pending_submit_mask(), 0);
}
