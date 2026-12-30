#[path = "../common/async_input_mock.rs"]
mod async_input_mock;
#[path = "../common/hub_mock.rs"]
mod hub_mock;

mod adapter_dpi_and_release_tests;
mod async_input_sender_error_recovery;
mod async_input_sender_tests;
mod async_wgc_session_tests;
mod async_worker_panic_drop;
mod async_worker_panic_liveness;
mod capture_hub_closed_retry;
mod capture_hub_lifecycle;
mod capture_hub_tests;
mod capture_safety;
mod com_tests;
mod d3d_and_timer_fallback_tests;
mod d3d_flush_and_monitors_tests;
mod d3d_update_region_tests;
mod d3d_wgc_and_input_edge_tests;
mod input_flush_tests;
mod input_tests;
mod input_tracker_safety;
mod media_timeline_and_service;
mod monitor_timer_tests;
mod notification_service_tests;
mod triple_buffer_spsc_and_throttle_tests;
mod triple_buffer_tests;
mod triple_core_stress;
mod triple_core_tests;
mod wgc_compat_tests;
