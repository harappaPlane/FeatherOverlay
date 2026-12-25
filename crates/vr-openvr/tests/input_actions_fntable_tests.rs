//! FFI boundary tests for `VR_IVRInput_FnTable` input wrappers.

#[path = "common/input_fntable_mock.rs"]
mod mock;

#[path = "input_fntable/actions_boundaries.rs"]
mod actions_boundaries;

#[path = "input_fntable/sample_hand.rs"]
mod sample_hand;
