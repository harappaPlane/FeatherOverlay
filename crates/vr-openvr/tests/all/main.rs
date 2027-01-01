#[path = "../common/json.rs"]
mod json;

#[path = "../common/input_fntable_mock.rs"]
mod mock;

#[path = "../common/laser_overlay_fn_mock.rs"]
mod laser_overlay_fn_mock;

mod actions_localization_tests;
mod assets_bindings;
mod assets_manifest;
mod battery_and_input;
mod battery_collection;
mod battery_poller_full_capacity;
mod bindings_action_mask_isolation;
mod bindings_coverage_tests;
mod bindings_manifest;
mod context_errors;
mod dual_hand_action_sets_tests;
mod dxgi_adapter_selection_tests;
mod ffi_abi;
mod ffi_fntables;
mod haptics_dispatch_tests;
mod hmd_pose_and_battery_sanitize_tests;
mod input_actions_fntable_tests;
mod laser_apply;
mod laser_d3d11_texture_tests;
mod laser_dot_surface_alignment_tests;
mod laser_math_tests;
mod laser_texture_halo_tests;
mod laser_visibility_cache_tests;
mod manifest_autolaunch_tests;
mod manifest_path_validation_tests;
mod overlay_slots_and_laser_theme;
mod poll_events_and_retry;
mod pose_tests;
mod scoped_action_sets_tests;
mod wrist_satellite_overlay_slots;
