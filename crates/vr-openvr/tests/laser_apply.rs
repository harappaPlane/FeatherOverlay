use std::cell::RefCell;
use std::ffi::c_void;

use domain::LaserVisual;
use glam::{Affine3A, Quat, Vec3};
use vr_openvr::VrError;
use vr_openvr::openvr_capi::{
    COLOR_SPACE_AUTO, HmdMatrix34_t, TEXTURE_TYPE_DIRECTX, VR_IVROverlay_FnTable,
    VR_OVERLAY_ERROR_NONE, VROverlayHandle_t, VRTextureBounds_t,
};
use vr_openvr::overlay::laser::{
    LASER_DOT_TEX_SIZE, LASER_DOT_Z_OFFSET_METERS, apply_laser_visual, generate_laser_beam_rgba,
    generate_laser_dot_rgba, laser_texture_bounds,
};
use vr_openvr::overlay::texture::{full_d3d11_bounds, make_d3d11_texture};

#[derive(Default)]
struct MockState {
    shown: Vec<VROverlayHandle_t>,
    hidden: Vec<VROverlayHandle_t>,
    bounds: Vec<(VROverlayHandle_t, VRTextureBounds_t)>,
    transforms: Vec<(VROverlayHandle_t, HmdMatrix34_t)>,
}

thread_local! {
    static MOCK: RefCell<MockState> = RefCell::new(MockState::default());
}

unsafe extern "system" fn mock_show(h: VROverlayHandle_t) -> i32 {
    MOCK.with(|m| m.borrow_mut().shown.push(h));
    VR_OVERLAY_ERROR_NONE
}

unsafe extern "system" fn mock_hide(h: VROverlayHandle_t) -> i32 {
    MOCK.with(|m| m.borrow_mut().hidden.push(h));
    VR_OVERLAY_ERROR_NONE
}

unsafe extern "system" fn mock_set_bounds(
    h: VROverlayHandle_t,
    bounds: *const VRTextureBounds_t,
) -> i32 {
    let b = unsafe { *bounds };
    MOCK.with(|m| m.borrow_mut().bounds.push((h, b)));
    VR_OVERLAY_ERROR_NONE
}

unsafe extern "system" fn mock_set_transform(
    h: VROverlayHandle_t,
    _origin: i32,
    mat: *const HmdMatrix34_t,
) -> i32 {
    let m34 = unsafe { *mat };
    MOCK.with(|m| m.borrow_mut().transforms.push((h, m34)));
    VR_OVERLAY_ERROR_NONE
}

fn make_mock_table() -> VR_IVROverlay_FnTable {
    let mut tbl: VR_IVROverlay_FnTable = unsafe { std::mem::zeroed() };
    tbl.ShowOverlay = Some(mock_show);
    tbl.HideOverlay = Some(mock_hide);
    tbl.SetOverlayTextureBounds = Some(mock_set_bounds);
    tbl.SetOverlayTransformAbsolute = Some(mock_set_transform);
    tbl
}

fn reset_mock() {
    MOCK.with(|m| *m.borrow_mut() = MockState::default());
}

#[test]
fn apply_laser_visual_updates_beam_and_dot_visibility_and_rejects_non_rigid() {
    let tbl = make_mock_table();
    let laser_h = 101;
    let dot_h = 202;
    let rigid =
        Affine3A::from_rotation_translation(Quat::from_rotation_y(0.25), Vec3::new(0.0, 1.3, -1.0));
    let hit = Vec3::new(0.1, 1.4, -2.0);

    // 1. Visible with hit point: shows both beam and offset hit dot.
    reset_mock();
    let vis_hit = LaserVisual {
        visible: true,
        transform: rigid,
        v_max: 0.5,
        hit_distance: 2.0,
        hit_point: Some(hit),
    };
    unsafe { apply_laser_visual(&tbl, laser_h, dot_h, &vis_hit) }.unwrap();
    MOCK.with(|m| {
        let s = m.borrow();
        assert_eq!(s.shown, vec![laser_h, dot_h]);
        assert!(s.hidden.is_empty());
        assert_eq!(s.bounds.len(), 1);
        assert_eq!(s.bounds[0], (laser_h, laser_texture_bounds(0.5)));
        assert_eq!(s.transforms.len(), 2);
        let (th, mat) = s.transforms[1];
        assert_eq!(th, dot_h);
        let expected_pos =
            hit + Vec3::from(rigid.matrix3.y_axis).normalize() * LASER_DOT_Z_OFFSET_METERS;
        let actual_pos = Vec3::new(mat.m[0][3], mat.m[1][3], mat.m[2][3]);
        assert!((actual_pos - expected_pos).length() < 1e-5);
        // Dot billboard normal (Z-axis column) must face -ray_dir (the beam's Y axis).
        let dot_z = Vec3::new(mat.m[0][2], mat.m[1][2], mat.m[2][2]);
        let expected_z = Vec3::from(rigid.matrix3.y_axis).normalize();
        assert!(
            (dot_z - expected_z).length() < 1e-5,
            "dot normal {dot_z:?} must match beam Y axis {expected_z:?}"
        );
    });

    // 2. Visible without hit point: shows beam, hides dot.
    reset_mock();
    let vis_miss = LaserVisual {
        visible: true,
        transform: rigid,
        v_max: 1.0,
        hit_distance: 4.0,
        hit_point: None,
    };
    unsafe { apply_laser_visual(&tbl, laser_h, dot_h, &vis_miss) }.unwrap();
    MOCK.with(|m| {
        let s = m.borrow();
        assert_eq!(s.shown, vec![laser_h]);
        assert_eq!(s.hidden, vec![dot_h]);
    });

    // 3. Hidden visual: hides both beam and dot.
    reset_mock();
    let hidden_vis = LaserVisual {
        visible: false,
        transform: rigid,
        v_max: 0.5,
        hit_distance: 2.0,
        hit_point: Some(hit),
    };
    unsafe { apply_laser_visual(&tbl, laser_h, dot_h, &hidden_vis) }.unwrap();
    MOCK.with(|m| {
        let s = m.borrow();
        assert!(s.shown.is_empty());
        assert_eq!(s.hidden, vec![laser_h, dot_h]);
    });

    // 4. Non-rigid transform is rejected with InvalidArgument.
    reset_mock();
    let bad_vis = LaserVisual {
        visible: true,
        transform: Affine3A::from_scale(Vec3::new(1.0, 2.0, 1.0)),
        v_max: 0.5,
        hit_distance: 2.0,
        hit_point: None,
    };
    let err = unsafe { apply_laser_visual(&tbl, laser_h, dot_h, &bad_vis) }.unwrap_err();
    assert!(matches!(err, VrError::InvalidArgument(_)));
}

#[test]
fn d3d11_texture_bounds_and_laser_beam_and_dot_rgba_generation() {
    let full = full_d3d11_bounds();
    assert_eq!(
        (full.uMin, full.vMin, full.uMax, full.vMax),
        (0.0, 0.0, 1.0, 1.0)
    );

    let dummy = 0x1234_usize as *mut c_void;
    let tex = make_d3d11_texture(dummy);
    assert_eq!(
        (tex.handle, tex.eType, tex.eColorSpace),
        (dummy, TEXTURE_TYPE_DIRECTX, COLOR_SPACE_AUTO)
    );

    // 2-split laser beam: upper half opaque, lower half fully transparent (alpha == 0)
    // with emissive RGB to avoid a black bilinear halo.
    let (bw, bh) = (4_u32, 16_u32);
    let beam = generate_laser_beam_rgba(bw, bh);
    assert_eq!(beam.len(), (bw * bh * 4) as usize);
    for y in 0..bh {
        for x in 0..bw {
            let idx = ((y * bw + x) as usize) * 4;
            if y < bh / 2 {
                assert_eq!(beam[idx + 3], 255, "upper ({x},{y}) must be opaque");
            } else {
                assert_eq!(&beam[idx..idx + 4], &[100, 210, 255, 0]);
            }
        }
    }
    assert_eq!(generate_laser_beam_rgba(0, 0).len(), 4);

    // Circular hit dot: opaque center, fully transparent corners.
    let ds = LASER_DOT_TEX_SIZE;
    let dot = generate_laser_dot_rgba(ds);
    assert_eq!(dot.len(), (ds * ds * 4) as usize);
    let alpha_at = |x: u32, y: u32| dot[((y * ds + x) as usize) * 4 + 3];
    assert_eq!(alpha_at(ds / 2, ds / 2), 255);
    assert_eq!(alpha_at(ds / 2 - 1, ds / 2 - 1), 255);
    for (cx, cy) in [(0, 0), (ds - 1, 0), (0, ds - 1), (ds - 1, ds - 1)] {
        assert_eq!(alpha_at(cx, cy), 0, "corner ({cx},{cy}) must be clear");
    }
    assert_eq!(generate_laser_dot_rgba(0), vec![235, 250, 255, 255]);
}
