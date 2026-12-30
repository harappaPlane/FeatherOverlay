use vr_openvr::openvr_capi::{INVALID_INPUT_VALUE_HANDLE, VRActiveActionSet_t};
use vr_openvr::{
    PRIORITY_GLOBAL, PRIORITY_OVERLAY_ACTIVE, ScopedActionSetDevices, ScopedActionSetHandles,
    build_active_action_sets_scoped,
};

const GLOBAL_SET: u64 = 11;
const ACTIVE_SET: u64 = 22;
const SCROLL_SET: u64 = 33;
const GRAB_DEPTH_SET: u64 = 44;

const LEFT_SRC: u64 = 0x1111;
const RIGHT_SRC: u64 = 0x2222;

fn handles() -> ScopedActionSetHandles {
    ScopedActionSetHandles {
        global: GLOBAL_SET,
        overlay_active: ACTIVE_SET,
        overlay_scroll: SCROLL_SET,
        overlay_grab_depth: GRAB_DEPTH_SET,
    }
}

fn find_active(sets: &[VRActiveActionSet_t], device: u64) -> Option<VRActiveActionSet_t> {
    sets.iter()
        .copied()
        .find(|s| s.ulActionSet == ACTIVE_SET && s.ulRestrictedToDevice == device)
}

#[test]
fn both_hands_high_priority_assigns_overlay_priority_independently() {
    let sets = build_active_action_sets_scoped(
        handles(),
        ScopedActionSetDevices {
            active: Some(LEFT_SRC),
            active_secondary: Some(RIGHT_SRC),
            passive: None,
            scroll: Some(RIGHT_SRC),
            grab_depth: None,
            block_vr_input: true,
        },
    );
    assert_eq!(sets.len(), 4);
    let global = sets.iter().find(|s| s.ulActionSet == GLOBAL_SET).unwrap();
    assert_eq!(global.nPriority, PRIORITY_GLOBAL);
    assert_eq!(global.ulRestrictedToDevice, INVALID_INPUT_VALUE_HANDLE);

    let left = find_active(&sets, LEFT_SRC).expect("left active set");
    let right = find_active(&sets, RIGHT_SRC).expect("right active set");
    assert_eq!(left.nPriority, PRIORITY_OVERLAY_ACTIVE);
    assert_eq!(right.nPriority, PRIORITY_OVERLAY_ACTIVE);

    let scroll = sets.iter().find(|s| s.ulActionSet == SCROLL_SET).unwrap();
    assert_eq!(scroll.ulRestrictedToDevice, RIGHT_SRC);
    assert_eq!(scroll.nPriority, PRIORITY_GLOBAL);
}

#[test]
fn single_hand_high_priority_keeps_empty_space_hand_at_global_priority() {
    // Only Left hitting overlay, Right pointing into empty VR space.
    let sets = build_active_action_sets_scoped(
        handles(),
        ScopedActionSetDevices {
            active: Some(LEFT_SRC),
            active_secondary: None,
            passive: Some(RIGHT_SRC),
            scroll: None,
            grab_depth: None,
            block_vr_input: true,
        },
    );
    assert_eq!(sets.len(), 3);
    assert_eq!(
        find_active(&sets, LEFT_SRC).unwrap().nPriority,
        PRIORITY_OVERLAY_ACTIVE
    );
    assert_eq!(
        find_active(&sets, RIGHT_SRC).unwrap().nPriority,
        PRIORITY_GLOBAL
    );

    // Neither hand blocked when block_vr_input is false.
    let unblocked = build_active_action_sets_scoped(
        handles(),
        ScopedActionSetDevices {
            active: Some(LEFT_SRC),
            active_secondary: Some(RIGHT_SRC),
            passive: None,
            scroll: None,
            grab_depth: Some(LEFT_SRC),
            block_vr_input: false,
        },
    );
    assert_eq!(
        find_active(&unblocked, LEFT_SRC).unwrap().nPriority,
        PRIORITY_GLOBAL
    );
    assert_eq!(
        find_active(&unblocked, RIGHT_SRC).unwrap().nPriority,
        PRIORITY_GLOBAL
    );
    let grab = unblocked
        .iter()
        .find(|s| s.ulActionSet == GRAB_DEPTH_SET)
        .unwrap();
    assert_eq!(grab.nPriority, PRIORITY_GLOBAL);
}

#[test]
fn duplicate_active_secondary_and_passive_are_deduplicated() {
    let sets = build_active_action_sets_scoped(
        handles(),
        ScopedActionSetDevices {
            active: Some(LEFT_SRC),
            active_secondary: Some(LEFT_SRC),
            passive: Some(LEFT_SRC),
            scroll: None,
            grab_depth: None,
            block_vr_input: true,
        },
    );
    assert_eq!(sets.len(), 2);
    assert_eq!(
        sets.iter().filter(|s| s.ulActionSet == ACTIVE_SET).count(),
        1
    );
    assert_eq!(
        find_active(&sets, LEFT_SRC).unwrap().nPriority,
        PRIORITY_OVERLAY_ACTIVE
    );

    // When active_secondary == passive, active_secondary wins (PRIORITY_OVERLAY_ACTIVE).
    let sets2 = build_active_action_sets_scoped(
        handles(),
        ScopedActionSetDevices {
            active: Some(LEFT_SRC),
            active_secondary: Some(RIGHT_SRC),
            passive: Some(RIGHT_SRC),
            scroll: None,
            grab_depth: None,
            block_vr_input: true,
        },
    );
    assert_eq!(sets2.len(), 3);
    assert_eq!(
        sets2.iter().filter(|s| s.ulActionSet == ACTIVE_SET).count(),
        2
    );
    assert_eq!(
        find_active(&sets2, RIGHT_SRC).unwrap().nPriority,
        PRIORITY_OVERLAY_ACTIVE
    );
}
