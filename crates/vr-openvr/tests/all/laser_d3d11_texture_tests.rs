use std::ffi::c_void;

use domain::{Rgba8, ThemePalette, UiConfig};
use vr_openvr::VrError;
use vr_openvr::openvr_capi::{COLOR_SPACE_AUTO, TEXTURE_TYPE_DIRECTX};
use vr_openvr::overlay::laser::{
    clear_laser_textures, generate_laser_beam_bgra_colored, generate_laser_beam_rgba_colored,
    generate_laser_dot_bgra_colored, generate_laser_dot_rgba_colored, submit_laser_d3d11_textures,
};

use crate::laser_overlay_fn_mock::{make_table, reset, state};

const ASYMMETRIC: Rgba8 = Rgba8::new(0x12, 0x34, 0xAB, 0xFF);

fn assert_bgra_matches_rgba(bgra: &[u8], rgba: &[u8]) {
    assert_eq!(bgra.len(), rgba.len());
    for (b, r) in bgra
        .as_chunks::<4>()
        .0
        .iter()
        .zip(rgba.as_chunks::<4>().0.iter())
    {
        assert_eq!(b, &[r[2], r[1], r[0], r[3]]);
    }
}

fn expected_core(color: Rgba8) -> [u8; 4] {
    let mix = |c: u8| (u32::from(c) * 13 + 255 * 87).div_ceil(100) as u8;
    [mix(color.b()), mix(color.g()), mix(color.r()), 255]
}

#[test]
fn beam_and_dot_bgra_match_rgba_and_are_halo_free() {
    let ui = UiConfig::default();
    let colors = ["charcoal", "paper", "stone", "midnight"].map(|name| {
        ThemePalette::builtin(name, &ui)
            .expect("builtin theme")
            .laser
    });
    for color in colors.into_iter().chain([ASYMMETRIC]) {
        let [r, g, b, _] = color.0;
        let (bw, bh) = (3_u32, 8_u32);
        let beam_rgba = generate_laser_beam_rgba_colored(bw, bh, color);
        let beam_bgra = generate_laser_beam_bgra_colored(bw, bh, color);
        assert_bgra_matches_rgba(&beam_bgra, &beam_rgba);
        for y in 0..bh {
            for x in 0..bw {
                let i = ((y * bw + x) as usize) * 4;
                let expected = if y < bh / 2 {
                    [b, g, r, 255]
                } else {
                    [b, g, r, 0]
                };
                assert_eq!(&beam_bgra[i..i + 4], &expected, "beam ({x},{y})");
            }
        }
        for size in [1_u32, 2, 5, 32] {
            let dot_rgba = generate_laser_dot_rgba_colored(size, color);
            let dot_bgra = generate_laser_dot_bgra_colored(size, color);
            assert_bgra_matches_rgba(&dot_bgra, &dot_rgba);
            for px in dot_bgra.as_chunks::<4>().0 {
                if px[3] == 0 {
                    assert_eq!(*px, [b, g, r, 0], "dot size {size} halo-free transparent");
                }
            }
        }
    }
}

#[test]
fn zero_dimensions_clamp_and_dot_core_is_brightened_bgra() {
    let color = ASYMMETRIC;
    let [r, g, b, _] = color.0;
    assert_eq!(
        generate_laser_beam_bgra_colored(0, 0, color),
        vec![b, g, r, 0]
    );
    assert_eq!(
        generate_laser_beam_bgra_colored(0, 2, color),
        vec![b, g, r, 255, b, g, r, 0]
    );
    let core = expected_core(color);
    assert_eq!(generate_laser_dot_bgra_colored(0, color), core.to_vec());
    assert_eq!(generate_laser_dot_bgra_colored(1, color), core.to_vec());
    let dot = generate_laser_dot_bgra_colored(32, color);
    let center = ((16 * 32 + 16) * 4) as usize;
    assert_eq!(&dot[center..center + 4], &core);
}

#[test]
fn submit_laser_happy_path_keeps_uv_bounds_untouched() {
    let tbl = make_table();
    reset(&[], &[]);
    let beam = 0x1000usize as *mut c_void;
    let dot = 0x2000usize as *mut c_void;
    unsafe { submit_laser_d3d11_textures(&tbl, 101, 202, beam, dot) }.expect("submit textures");
    state(|s| {
        assert_eq!(
            s.set_calls,
            vec![
                (101, 0x1000, TEXTURE_TYPE_DIRECTX, COLOR_SPACE_AUTO),
                (202, 0x2000, TEXTURE_TYPE_DIRECTX, COLOR_SPACE_AUTO),
            ]
        );
        assert_eq!(s.bounds_calls, 0);
        assert!(s.clear_calls.is_empty());
    });
}

#[test]
fn submit_laser_rejects_null_pointers_without_ffi_calls() {
    let tbl = make_table();
    let beam = 0x1000usize as *mut c_void;
    let dot = 0x2000usize as *mut c_void;
    for (beam_ptr, dot_ptr) in [
        (std::ptr::null_mut(), dot),
        (beam, std::ptr::null_mut()),
        (std::ptr::null_mut(), std::ptr::null_mut()),
    ] {
        reset(&[], &[]);
        let err =
            unsafe { submit_laser_d3d11_textures(&tbl, 101, 202, beam_ptr, dot_ptr) }.unwrap_err();
        assert!(matches!(err, VrError::InvalidArgument(_)), "got {err:?}");
        state(|s| {
            assert!(s.set_calls.is_empty());
            assert_eq!(s.bounds_calls, 0);
        });
    }
}

fn assert_set_texture_error(results: &[i32], expected_code: i32) {
    let tbl = make_table();
    let beam = 0x1000usize as *mut c_void;
    let dot = 0x2000usize as *mut c_void;
    reset(results, &[]);
    let err = unsafe { submit_laser_d3d11_textures(&tbl, 101, 202, beam, dot) }.unwrap_err();
    match err {
        VrError::OverlayError {
            op: "SetOverlayTexture",
            code,
        } => assert_eq!(code, expected_code, "results {results:?}"),
        other => panic!("expected SetOverlayTexture error {expected_code}, got {other:?}"),
    }
    state(|s| {
        let handles: Vec<_> = s.set_calls.iter().map(|call| call.0).collect();
        assert_eq!(
            handles,
            vec![101, 202],
            "both handles submitted for {results:?}"
        );
        assert_eq!(s.bounds_calls, 0, "results {results:?}");
    });
}

#[test]
fn submit_laser_first_error_still_submits_second_handle() {
    assert_set_texture_error(&[23], 23);
}

#[test]
fn submit_laser_returns_first_error_when_both_calls_fail() {
    assert_set_texture_error(&[23, 24], 23);
}

#[test]
fn submit_laser_second_error_only_returns_second_error() {
    assert_set_texture_error(&[0, 24], 24);
}

#[test]
fn clear_laser_clears_both_handles_and_returns_first_error() {
    let tbl = make_table();
    let clear = |results: &[i32]| {
        reset(&[], results);
        let result = unsafe { clear_laser_textures(&tbl, 101, 202) };
        let calls = state(|s| s.clear_calls.clone());
        (result, calls)
    };
    let (result, calls) = clear(&[]);
    result.expect("both clear calls succeed");
    assert_eq!(calls, vec![101, 202]);

    for (results, expected_code) in [([23, 0], 23), ([0, 24], 24), ([23, 24], 23)] {
        let (result, calls) = clear(&results);
        match result {
            Err(VrError::OverlayError {
                op: "ClearOverlayTexture",
                code,
            }) => assert_eq!(code, expected_code),
            other => panic!("expected ClearOverlayTexture error {expected_code}, got {other:?}"),
        }
        assert_eq!(
            calls,
            vec![101, 202],
            "both handles cleared for {results:?}"
        );
    }
}
