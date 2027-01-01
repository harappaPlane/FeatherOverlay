//! Mock `VR_IVROverlay_FnTable` helpers for laser D3D11 texture boundary tests.

use std::cell::RefCell;
use std::collections::VecDeque;

use vr_openvr::openvr_capi::{
    Texture_t, VR_IVROverlay_FnTable, VR_OVERLAY_ERROR_NONE, VROverlayHandle_t, VRTextureBounds_t,
};

pub type SetCall = (VROverlayHandle_t, usize, i32, i32);

#[derive(Default)]
pub struct MockState {
    pub set_calls: Vec<SetCall>,
    pub bounds_calls: usize,
    pub clear_calls: Vec<VROverlayHandle_t>,
    set_results: VecDeque<i32>,
    clear_results: VecDeque<i32>,
}

thread_local! {
    static MOCK: RefCell<MockState> = RefCell::new(MockState::default());
}

unsafe extern "system" fn mock_set_texture(h: VROverlayHandle_t, tex: *const Texture_t) -> i32 {
    let t = unsafe { *tex };
    MOCK.with(|m| {
        let mut s = m.borrow_mut();
        s.set_calls
            .push((h, t.handle as usize, t.eType, t.eColorSpace));
        s.set_results.pop_front().unwrap_or(VR_OVERLAY_ERROR_NONE)
    })
}

unsafe extern "system" fn mock_set_bounds(
    _h: VROverlayHandle_t,
    _b: *const VRTextureBounds_t,
) -> i32 {
    MOCK.with(|m| m.borrow_mut().bounds_calls += 1);
    VR_OVERLAY_ERROR_NONE
}

unsafe extern "system" fn mock_clear_texture(h: VROverlayHandle_t) -> i32 {
    MOCK.with(|m| {
        let mut s = m.borrow_mut();
        s.clear_calls.push(h);
        s.clear_results.pop_front().unwrap_or(VR_OVERLAY_ERROR_NONE)
    })
}

pub fn make_table() -> VR_IVROverlay_FnTable {
    let mut tbl: VR_IVROverlay_FnTable = unsafe { std::mem::zeroed() };
    tbl.SetOverlayTexture = Some(mock_set_texture);
    tbl.SetOverlayTextureBounds = Some(mock_set_bounds);
    tbl.ClearOverlayTexture = Some(mock_clear_texture);
    tbl
}

pub fn state<R>(f: impl FnOnce(&MockState) -> R) -> R {
    MOCK.with(|m| f(&m.borrow()))
}

pub fn reset(set_results: &[i32], clear_results: &[i32]) {
    MOCK.with(|m| {
        *m.borrow_mut() = MockState {
            set_results: set_results.iter().copied().collect(),
            clear_results: clear_results.iter().copied().collect(),
            ..MockState::default()
        };
    });
}
