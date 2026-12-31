use domain::OverlayId;
use vr_openvr::overlay::{
    CONTENT_OVERLAY_COUNT, LASER_DOT_SLOT_INDEX, LASER_LEFT_DOT_SLOT_INDEX, LASER_LEFT_SLOT_INDEX,
    LASER_RIGHT_DOT_SLOT_INDEX, LASER_RIGHT_SLOT_INDEX, LASER_SLOT_INDEX, OVERLAY_SLOT_COUNT,
    content_overlay_ids, is_premultiplied_overlay, overlay_slot_index,
};

#[test]
fn overlay_constants_reserve_26_slots_with_satellites_before_lasers() {
    assert_eq!(OVERLAY_SLOT_COUNT, 26);
    assert_eq!(CONTENT_OVERLAY_COUNT, 22);
    assert_eq!(LASER_LEFT_SLOT_INDEX, 22);
    assert_eq!(LASER_LEFT_DOT_SLOT_INDEX, 23);
    assert_eq!(LASER_RIGHT_SLOT_INDEX, 24);
    assert_eq!(LASER_RIGHT_DOT_SLOT_INDEX, 25);
    assert_eq!(LASER_SLOT_INDEX, LASER_LEFT_SLOT_INDEX);
    assert_eq!(LASER_DOT_SLOT_INDEX, LASER_LEFT_DOT_SLOT_INDEX);
    assert_eq!(CONTENT_OVERLAY_COUNT, LASER_SLOT_INDEX);
    const { assert!(LASER_LEFT_SLOT_INDEX < LASER_LEFT_DOT_SLOT_INDEX) };
    const { assert!(LASER_LEFT_DOT_SLOT_INDEX < LASER_RIGHT_SLOT_INDEX) };
    const { assert!(LASER_RIGHT_SLOT_INDEX < LASER_RIGHT_DOT_SLOT_INDEX) };
}

#[test]
fn wrist_satellite_slot_indices_sit_between_wrist_and_laser() {
    let wrist = overlay_slot_index(OverlayId::Wrist).expect("Wrist slot");
    let media = overlay_slot_index(OverlayId::WristMedia).expect("WristMedia slot");
    let battery = overlay_slot_index(OverlayId::WristBattery).expect("WristBattery slot");
    let toast = overlay_slot_index(OverlayId::WristToast).expect("WristToast slot");

    assert_eq!((wrist, media, battery, toast), (17, 18, 19, 20));
    for idx in [wrist, media, battery, toast] {
        assert!(idx < LASER_SLOT_INDEX);
    }
    assert_eq!(overlay_slot_index(OverlayId::Keyboard), Some(16));
    assert!(media < battery && battery < toast);

    let settings = overlay_slot_index(OverlayId::Settings).expect("Settings slot");
    assert_eq!(settings, 21);
    assert!(toast < settings && settings < LASER_SLOT_INDEX);
}

#[test]
fn wrist_satellite_surfaces_require_premultiplied_alpha() {
    for id in [
        OverlayId::WristMedia,
        OverlayId::WristBattery,
        OverlayId::WristToast,
        OverlayId::Settings,
    ] {
        assert!(is_premultiplied_overlay(id), "{id:?} must be premultiplied");
    }
    assert!(!is_premultiplied_overlay(OverlayId::Desktop(0)));
    assert!(!is_premultiplied_overlay(OverlayId::Desktop(7)));
}

#[test]
fn content_overlay_ids_cover_all_22_content_slots_uniquely() {
    let ids = content_overlay_ids();
    assert_eq!(ids.len(), CONTENT_OVERLAY_COUNT);
    assert_eq!(ids.len(), 22);

    for id in [
        OverlayId::Keyboard,
        OverlayId::Wrist,
        OverlayId::WristMedia,
        OverlayId::WristBattery,
        OverlayId::WristToast,
        OverlayId::Settings,
    ] {
        assert!(ids.contains(&id), "missing {id:?}");
    }

    let mut seen = [false; OVERLAY_SLOT_COUNT];
    for id in ids {
        let slot = overlay_slot_index(id).expect("content overlay must map to a slot");
        assert!(
            slot < LASER_SLOT_INDEX,
            "{id:?} slot {slot} must precede laser"
        );
        assert!(!seen[slot], "duplicate slot {slot} for {id:?}");
        seen[slot] = true;
    }
    assert_eq!(seen.iter().filter(|&&used| used).count(), 22);
    assert!(!seen[LASER_LEFT_SLOT_INDEX]);
    assert!(!seen[LASER_LEFT_DOT_SLOT_INDEX]);
    assert!(!seen[LASER_RIGHT_SLOT_INDEX]);
    assert!(!seen[LASER_RIGHT_DOT_SLOT_INDEX]);
}
