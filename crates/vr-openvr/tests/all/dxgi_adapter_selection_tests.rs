//! Pack H tests for OpenVR `GetDXGIOutputInfo` adapter extraction and table slot layout.

use std::mem::{offset_of, size_of};

use vr_openvr::dxgi_adapter_index_from_table;
use vr_openvr::openvr_capi::VR_IVRSystem_FnTable;

unsafe extern "system" fn write_minus_one(out: *mut i32) {
    unsafe { *out = -1 };
}

unsafe extern "system" fn write_zero(out: *mut i32) {
    unsafe { *out = 0 };
}

unsafe extern "system" fn write_two(out: *mut i32) {
    unsafe { *out = 2 };
}

fn zeroed_system_table() -> VR_IVRSystem_FnTable {
    unsafe { std::mem::zeroed() }
}

#[test]
fn dxgi_adapter_index_returns_none_without_callback_or_negative_index() {
    let mut table = zeroed_system_table();
    assert_eq!(dxgi_adapter_index_from_table(&table), None);

    table.GetDXGIOutputInfo = Some(write_minus_one);
    assert_eq!(dxgi_adapter_index_from_table(&table), None);
}

#[test]
fn dxgi_adapter_index_maps_non_negative_indices_to_u32() {
    let mut table = zeroed_system_table();

    table.GetDXGIOutputInfo = Some(write_zero);
    assert_eq!(dxgi_adapter_index_from_table(&table), Some(0));

    table.GetDXGIOutputInfo = Some(write_two);
    assert_eq!(dxgi_adapter_index_from_table(&table), Some(2));
}

#[test]
fn system_fntable_get_dxgi_output_info_occupies_slot_seven() {
    assert_eq!(
        offset_of!(VR_IVRSystem_FnTable, GetDXGIOutputInfo),
        7 * size_of::<usize>()
    );
}
