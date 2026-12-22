use vr_openvr::openvr_capi::VRActiveActionSet_t;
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

fn devices(
    active: Option<u64>,
    scroll: Option<u64>,
    grab_depth: Option<u64>,
    block_vr_input: bool,
) -> ScopedActionSetDevices {
    ScopedActionSetDevices {
        active,
        scroll,
        grab_depth,
        block_vr_input,
    }
}

fn entry(sets: &[VRActiveActionSet_t], set_handle: u64) -> &VRActiveActionSet_t {
    sets.iter()
        .find(|s| s.ulActionSet == set_handle)
        .unwrap_or_else(|| panic!("missing action set handle {set_handle}"))
}

fn assert_scoped(sets: &[VRActiveActionSet_t], set_handle: u64, restricted_to: u64, priority: i32) {
    let set = entry(sets, set_handle);
    assert_eq!(
        set.ulRestrictedToDevice, restricted_to,
        "restriction for set {set_handle}"
    );
    assert_eq!(set.nPriority, priority, "priority for set {set_handle}");
    assert_eq!(set.ulSecondaryActionSet, 0);
}

#[test]
fn block_vr_input_false_keeps_every_set_at_global_priority() {
    let sets = build_active_action_sets_scoped(
        handles(),
        devices(Some(RIGHT_SRC), Some(LEFT_SRC), Some(RIGHT_SRC), false),
    );
    assert_eq!(sets.len(), 4);
    assert_scoped(&sets, GLOBAL_SET, 0, PRIORITY_GLOBAL);
    assert_scoped(&sets, ACTIVE_SET, RIGHT_SRC, PRIORITY_GLOBAL);
    assert_scoped(&sets, SCROLL_SET, LEFT_SRC, PRIORITY_GLOBAL);
    assert_scoped(&sets, GRAB_DEPTH_SET, RIGHT_SRC, PRIORITY_GLOBAL);
}

#[test]
fn block_vr_input_false_still_applies_per_hand_device_restrictions() {
    let sets = build_active_action_sets_scoped(
        handles(),
        devices(Some(LEFT_SRC), Some(LEFT_SRC), Some(LEFT_SRC), false),
    );
    assert_eq!(sets.len(), 4);
    for handle in [ACTIVE_SET, SCROLL_SET, GRAB_DEPTH_SET] {
        assert_scoped(&sets, handle, LEFT_SRC, PRIORITY_GLOBAL);
    }

    let split = build_active_action_sets_scoped(
        handles(),
        devices(Some(LEFT_SRC), Some(RIGHT_SRC), Some(LEFT_SRC), false),
    );
    assert_eq!(split.len(), 4);
    assert_scoped(&split, ACTIVE_SET, LEFT_SRC, PRIORITY_GLOBAL);
    assert_scoped(&split, SCROLL_SET, RIGHT_SRC, PRIORITY_GLOBAL);
    assert_scoped(&split, GRAB_DEPTH_SET, LEFT_SRC, PRIORITY_GLOBAL);
}

#[test]
fn block_vr_input_true_prioritizes_active_and_grab_but_not_scroll() {
    let sets = build_active_action_sets_scoped(
        handles(),
        devices(Some(RIGHT_SRC), Some(LEFT_SRC), Some(RIGHT_SRC), true),
    );
    assert_eq!(sets.len(), 4);
    assert_scoped(&sets, GLOBAL_SET, 0, PRIORITY_GLOBAL);
    assert_scoped(&sets, ACTIVE_SET, RIGHT_SRC, PRIORITY_OVERLAY_ACTIVE);
    assert_scoped(&sets, SCROLL_SET, LEFT_SRC, PRIORITY_GLOBAL);
    assert_scoped(&sets, GRAB_DEPTH_SET, RIGHT_SRC, PRIORITY_OVERLAY_ACTIVE);
}

#[test]
fn block_vr_input_true_scroll_never_blocks_vr_even_when_active_is_idle() {
    let sets =
        build_active_action_sets_scoped(handles(), devices(None, Some(RIGHT_SRC), None, true));
    assert_eq!(sets.len(), 2);
    assert_scoped(&sets, GLOBAL_SET, 0, PRIORITY_GLOBAL);
    assert_scoped(&sets, SCROLL_SET, RIGHT_SRC, PRIORITY_GLOBAL);
    assert!(sets.iter().all(|s| s.ulActionSet != ACTIVE_SET));
    assert!(sets.iter().all(|s| s.ulActionSet != GRAB_DEPTH_SET));
}

#[test]
fn missing_devices_omit_their_sets_for_both_block_modes() {
    for block_vr_input in [false, true] {
        let idle =
            build_active_action_sets_scoped(handles(), devices(None, None, None, block_vr_input));
        assert_eq!(idle.len(), 1);
        assert_scoped(&idle, GLOBAL_SET, 0, PRIORITY_GLOBAL);

        let only_grab = build_active_action_sets_scoped(
            handles(),
            devices(None, None, Some(LEFT_SRC), block_vr_input),
        );
        assert_eq!(only_grab.len(), 2);
        assert_scoped(&only_grab, GLOBAL_SET, 0, PRIORITY_GLOBAL);
        let expected = if block_vr_input {
            PRIORITY_OVERLAY_ACTIVE
        } else {
            PRIORITY_GLOBAL
        };
        assert_scoped(&only_grab, GRAB_DEPTH_SET, LEFT_SRC, expected);

        let active_and_scroll = build_active_action_sets_scoped(
            handles(),
            devices(Some(LEFT_SRC), Some(RIGHT_SRC), None, block_vr_input),
        );
        assert_eq!(active_and_scroll.len(), 3);
        assert_scoped(&active_and_scroll, GLOBAL_SET, 0, PRIORITY_GLOBAL);
        assert_scoped(&active_and_scroll, ACTIVE_SET, LEFT_SRC, expected);
        assert_scoped(&active_and_scroll, SCROLL_SET, RIGHT_SRC, PRIORITY_GLOBAL);
        assert!(
            active_and_scroll
                .iter()
                .all(|s| s.ulActionSet != GRAB_DEPTH_SET)
        );
    }
}
