use std::cell::RefCell;

use domain::LaserVisual;
use glam::{Affine3A, Quat, Vec3};
use vr_openvr::openvr_capi::{
    HmdMatrix34_t, VR_IVROverlay_FnTable, VR_OVERLAY_ERROR_NONE, VROverlayHandle_t,
    VRTextureBounds_t,
};
use vr_openvr::overlay::laser::{LaserVisibilityCache, apply_laser_visual_cached};

const BEAM_HANDLE: VROverlayHandle_t = 101;
const DOT_HANDLE: VROverlayHandle_t = 202;

#[derive(Clone, Default)]
struct MockState {
    shown: Vec<VROverlayHandle_t>,
    hidden: Vec<VROverlayHandle_t>,
    bounds_calls: usize,
    transform_calls: usize,
}

thread_local! {
    static MOCK: RefCell<MockState> = RefCell::new(MockState::default());
}

unsafe extern "system" fn mock_show(handle: VROverlayHandle_t) -> i32 {
    MOCK.with(|m| m.borrow_mut().shown.push(handle));
    VR_OVERLAY_ERROR_NONE
}

unsafe extern "system" fn mock_hide(handle: VROverlayHandle_t) -> i32 {
    MOCK.with(|m| m.borrow_mut().hidden.push(handle));
    VR_OVERLAY_ERROR_NONE
}

unsafe extern "system" fn mock_set_bounds(
    _handle: VROverlayHandle_t,
    _bounds: *const VRTextureBounds_t,
) -> i32 {
    MOCK.with(|m| m.borrow_mut().bounds_calls += 1);
    VR_OVERLAY_ERROR_NONE
}

unsafe extern "system" fn mock_set_transform(
    _handle: VROverlayHandle_t,
    _origin: i32,
    _matrix: *const HmdMatrix34_t,
) -> i32 {
    MOCK.with(|m| m.borrow_mut().transform_calls += 1);
    VR_OVERLAY_ERROR_NONE
}

fn make_mock_table() -> VR_IVROverlay_FnTable {
    let mut table: VR_IVROverlay_FnTable = unsafe { std::mem::zeroed() };
    table.ShowOverlay = Some(mock_show);
    table.HideOverlay = Some(mock_hide);
    table.SetOverlayTextureBounds = Some(mock_set_bounds);
    table.SetOverlayTransformAbsolute = Some(mock_set_transform);
    table
}

fn reset_mock() {
    MOCK.with(|m| *m.borrow_mut() = MockState::default());
}

fn snapshot() -> MockState {
    MOCK.with(|m| m.borrow().clone())
}

fn count_handle(handles: &[VROverlayHandle_t], target: VROverlayHandle_t) -> usize {
    handles.iter().filter(|&&handle| handle == target).count()
}

fn make_visual(visible: bool, v_max: f32, hit_point: Option<Vec3>) -> LaserVisual {
    LaserVisual {
        visible,
        transform: Affine3A::from_rotation_translation(
            Quat::from_rotation_y(0.25),
            Vec3::new(0.0, 1.3, -1.0),
        ),
        v_max,
        hit_point,
        hit_distance: if hit_point.is_some() { 2.0 } else { 4.0 },
    }
}

fn apply_cached(
    table: &VR_IVROverlay_FnTable,
    visual: &LaserVisual,
    cache: &mut LaserVisibilityCache,
) {
    unsafe { apply_laser_visual_cached(table, BEAM_HANDLE, DOT_HANDLE, visual, cache) }.unwrap();
}

#[test]
fn apply_laser_visual_cached_emits_visibility_ipc_only_on_transitions() {
    let table = make_mock_table();
    let mut cache = LaserVisibilityCache::default();
    let hit = Vec3::new(0.1, 1.4, -2.0);
    let hidden = make_visual(false, 0.0, None);
    let visible_hit = make_visual(true, 0.5, Some(hit));

    // Tick 0: default cache is already hidden; a hidden visual emits no visibility IPC.
    reset_mock();
    apply_cached(&table, &hidden, &mut cache);
    let s = snapshot();
    assert!(s.shown.is_empty(), "shown={:?}", s.shown);
    assert!(s.hidden.is_empty(), "hidden={:?}", s.hidden);

    // Tick 1: first visible frame with a hit point shows beam and dot exactly once.
    reset_mock();
    apply_cached(&table, &visible_hit, &mut cache);
    let s = snapshot();
    assert_eq!(s.shown.len(), 2, "shown={:?}", s.shown);
    assert_eq!(count_handle(&s.shown, BEAM_HANDLE), 1);
    assert_eq!(count_handle(&s.shown, DOT_HANDLE), 1);
    assert!(s.hidden.is_empty(), "hidden={:?}", s.hidden);

    // Ticks 2-6: moving visible laser (90Hz) emits zero extra visibility IPC,
    // but still refreshes beam bounds and both transforms every tick.
    reset_mock();
    for step in 0..5 {
        let next_hit = hit + Vec3::new(0.01 * step as f32, 0.0, 0.0);
        let visual = make_visual(true, 0.5 + 0.05 * step as f32, Some(next_hit));
        apply_cached(&table, &visual, &mut cache);
    }
    let s = snapshot();
    assert!(s.shown.is_empty(), "steady re-show={:?}", s.shown);
    assert!(s.hidden.is_empty(), "steady hide={:?}", s.hidden);
    assert_eq!(s.bounds_calls, 5, "beam UV bounds refresh every tick");
    assert_eq!(
        s.transform_calls, 10,
        "beam + dot transforms refresh every tick"
    );

    // Tick 7: visible beam loses hit point -> hide dot only, never re-show beam.
    reset_mock();
    let visible_miss = make_visual(true, 0.8, None);
    apply_cached(&table, &visible_miss, &mut cache);
    let s = snapshot();
    assert_eq!(count_handle(&s.hidden, DOT_HANDLE), 1);
    assert_eq!(count_handle(&s.hidden, BEAM_HANDLE), 0);
    assert!(s.shown.is_empty(), "miss shown={:?}", s.shown);

    // Tick 8: hidden visual -> hide beam only; dot is already hidden.
    reset_mock();
    apply_cached(&table, &hidden, &mut cache);
    let s = snapshot();
    assert_eq!(count_handle(&s.hidden, BEAM_HANDLE), 1);
    assert_eq!(count_handle(&s.hidden, DOT_HANDLE), 0);
    assert!(s.shown.is_empty(), "hide shown={:?}", s.shown);

    // Tick 9: re-show after full hide restores both overlays.
    reset_mock();
    apply_cached(&table, &visible_hit, &mut cache);
    let s = snapshot();
    assert_eq!(count_handle(&s.shown, BEAM_HANDLE), 1);
    assert_eq!(count_handle(&s.shown, DOT_HANDLE), 1);
    assert!(s.hidden.is_empty(), "re-show hidden={:?}", s.hidden);
}
