use vr_openvr::openvr_capi::VRActiveActionSet_t;
use vr_openvr::{PRIORITY_GLOBAL, PRIORITY_OVERLAY_ACTIVE, build_active_action_sets_scoped};

fn active_set_handle(set: &VRActiveActionSet_t) -> u64 {
    set.ulActionSet
}

#[test]
fn scoped_action_sets_follow_hand_restrictions_and_priority() {
    let (global_set, active_set, scroll_set) = (11_u64, 22_u64, 33_u64);
    let (left_src, right_src) = (0x1111_u64, 0x2222_u64);

    // (None, None): only global, unrestricted at lowest priority.
    let idle = build_active_action_sets_scoped(global_set, active_set, scroll_set, None, None);
    assert_eq!(idle.len(), 1);
    assert_eq!(active_set_handle(&idle[0]), global_set);
    assert_eq!(idle[0].ulRestrictedToDevice, 0);
    assert_eq!(idle[0].nPriority, PRIORITY_GLOBAL);
    assert_eq!(idle[0].ulSecondaryActionSet, 0);

    // (Some(right_src), None): active set restricted to right; scroll absent.
    let active =
        build_active_action_sets_scoped(global_set, active_set, scroll_set, Some(right_src), None);
    assert_eq!(active.len(), 2);
    assert_eq!(active_set_handle(&active[0]), global_set);
    assert_eq!(active[0].ulRestrictedToDevice, 0);
    assert_eq!(active_set_handle(&active[1]), active_set);
    assert_eq!(active[1].ulRestrictedToDevice, right_src);
    assert_eq!(active[1].nPriority, PRIORITY_OVERLAY_ACTIVE);
    assert!(active.iter().all(|s| s.ulActionSet != scroll_set));

    // (Some(left_src), Some(left_src)): both active and scroll scoped to left.
    let both = build_active_action_sets_scoped(
        global_set,
        active_set,
        scroll_set,
        Some(left_src),
        Some(left_src),
    );
    assert_eq!(both.len(), 3);
    assert_eq!(active_set_handle(&both[0]), global_set);
    assert_eq!(both[0].ulRestrictedToDevice, 0);
    assert_eq!(active_set_handle(&both[1]), active_set);
    assert_eq!(both[1].ulRestrictedToDevice, left_src);
    assert_eq!(both[1].nPriority, PRIORITY_OVERLAY_ACTIVE);
    assert_eq!(active_set_handle(&both[2]), scroll_set);
    assert_eq!(both[2].ulRestrictedToDevice, left_src);
    assert_eq!(both[2].nPriority, PRIORITY_OVERLAY_ACTIVE);

    // Independent hand scopes stay separated.
    let split = build_active_action_sets_scoped(
        global_set,
        active_set,
        scroll_set,
        Some(left_src),
        Some(right_src),
    );
    assert_eq!(split.len(), 3);
    assert_eq!(split[1].ulRestrictedToDevice, left_src);
    assert_eq!(split[2].ulRestrictedToDevice, right_src);
}
