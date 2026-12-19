use app::{should_refresh_monitors, should_restart_wgc};

#[test]
fn should_restart_wgc_matches_frozen_contract_cases() {
    // Same monitor, not closed, active capture matches: no unnecessary WGC restart
    // on in-place resize or unrelated secondary-monitor hotplug.
    assert!(!should_restart_wgc(false, Some(10), Some(10), Some(10)));

    // WGC `Closed` always forces a restart.
    assert!(should_restart_wgc(true, Some(10), Some(10), Some(10)));

    // Target monitor changed -> restart.
    assert!(should_restart_wgc(false, Some(10), Some(20), Some(10)));
    // Previous/target mismatch still forces restart even if active already matches target.
    assert!(should_restart_wgc(false, Some(10), Some(20), Some(20)));

    // Active capture missing -> restart/retry.
    assert!(should_restart_wgc(false, Some(10), Some(10), None));

    // Active capture still bound to a different monitor than target -> restart.
    assert!(should_restart_wgc(false, Some(10), Some(10), Some(20)));

    // Monitor disconnected leaving none -> stop/restart path.
    assert!(should_restart_wgc(false, Some(10), None, Some(10)));
}

#[test]
fn layout_only_change_refreshes_topology_without_restarting_healthy_wgc() {
    // In-place resolution change or secondary hotplug: layout hash changed, so topology
    // must be re-synced, but the active target monitor is unchanged.
    assert!(should_refresh_monitors(false, true, true, true));
    assert!(!should_restart_wgc(false, Some(10), Some(10), Some(10)));

    // Closed event or target monitor change requires both topology refresh and restart.
    assert!(should_refresh_monitors(true, true, true, true));
    assert!(should_restart_wgc(true, Some(10), Some(10), Some(10)));
    assert!(should_restart_wgc(false, Some(10), Some(20), Some(10)));
}

#[test]
fn transient_capture_start_failure_retries_on_next_tick_then_stabilizes() {
    // Tick N: switch_monitor/start_monitor failed -> no active capture on target.
    assert!(should_refresh_monitors(false, false, true, false));
    assert!(should_restart_wgc(false, Some(10), Some(10), None));

    // Tick N+1: retry succeeded and capture now tracks the same target -> stable.
    assert!(!should_refresh_monitors(false, false, true, true));
    assert!(!should_restart_wgc(false, Some(10), Some(10), Some(10)));

    // Tick N+2: monitor switch succeeded after active capture changed.
    assert!(should_restart_wgc(false, Some(10), Some(20), Some(10)));
    let next_active = Some(20);
    assert!(!should_restart_wgc(false, Some(20), Some(20), next_active));
}
