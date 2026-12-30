//! PR-A (P0-11) regression tests: `D3dContext::update_texture_region` must
//! validate texture format (BGRA8), SampleDesc.Count == 1, and D3D11_BOX bounds
//! before calling `UpdateSubresource`.

use platform_win::{D3dContext, PlatformError};
use windows::Win32::Graphics::Direct3D11::{
    D3D11_BIND_SHADER_RESOURCE, D3D11_TEXTURE2D_DESC, D3D11_USAGE_DEFAULT, ID3D11Texture2D,
};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_FORMAT, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_R8G8B8A8_UNORM,
    DXGI_FORMAT_R16G16B16A16_FLOAT, DXGI_SAMPLE_DESC,
};

fn create_test_texture(
    d3d: &D3dContext,
    width: u32,
    height: u32,
    format: DXGI_FORMAT,
    sample_count: u32,
) -> Option<ID3D11Texture2D> {
    let desc = D3D11_TEXTURE2D_DESC {
        Width: width,
        Height: height,
        MipLevels: 1,
        ArraySize: 1,
        Format: format,
        SampleDesc: DXGI_SAMPLE_DESC {
            Count: sample_count,
            Quality: 0,
        },
        Usage: D3D11_USAGE_DEFAULT,
        BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
        CPUAccessFlags: 0,
        MiscFlags: 0,
    };
    let mut tex = None;
    unsafe { d3d.device().CreateTexture2D(&desc, None, Some(&mut tex)) }.ok()?;
    tex
}

#[test]
fn update_texture_region_accepts_valid_bgra8_and_rejects_out_of_bounds_and_wrong_format() {
    let d3d = match D3dContext::new() {
        Ok(ctx) => ctx,
        Err(err) => {
            eprintln!("skipping D3D11 smoke test (no D3D11 device available): {err}");
            return;
        }
    };

    let tex = create_test_texture(&d3d, 16, 16, DXGI_FORMAT_B8G8R8A8_UNORM, 1)
        .expect("BGRA8 16x16 texture creation must succeed");

    // Valid full and partial regions succeed.
    let valid_buf = vec![0xFFu8; 8 * 8 * 4];
    d3d.update_texture_region(&tex, 0, 0, 8, 8, 8 * 4, &valid_buf)
        .expect("in-bounds partial update must succeed");
    d3d.update_texture_region(&tex, 8, 8, 8, 8, 8 * 4, &valid_buf)
        .expect("exact edge-touching update (right==16, bottom==16) must succeed");

    // Out-of-bounds right > Width and bottom > Height must return InvalidArgument.
    let err_x = d3d.update_texture_region(&tex, 10, 0, 8, 8, 8 * 4, &valid_buf);
    assert!(
        matches!(err_x, Err(PlatformError::InvalidArgument(_))),
        "right > Width must be rejected, got {err_x:?}"
    );
    let err_y = d3d.update_texture_region(&tex, 0, 10, 8, 8, 8 * 4, &valid_buf);
    assert!(
        matches!(err_y, Err(PlatformError::InvalidArgument(_))),
        "bottom > Height must be rejected, got {err_y:?}"
    );

    // Arithmetic overflow (u32::MAX + width) must also be rejected.
    let err_overflow = d3d.update_texture_region(&tex, u32::MAX, 0, 4, 4, 4 * 4, &valid_buf);
    assert!(
        matches!(err_overflow, Err(PlatformError::InvalidArgument(_))),
        "u32 overflow in box bounds must be rejected, got {err_overflow:?}"
    );

    // Zero width/height must be rejected.
    let err_zero = d3d.update_texture_region(&tex, 0, 0, 0, 8, 4, &valid_buf);
    assert!(matches!(err_zero, Err(PlatformError::InvalidArgument(_))));

    // Non-BGRA8 formats must be rejected to prevent 4-byte-per-pixel assumption UB.
    for fmt in [DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_FORMAT_R16G16B16A16_FLOAT] {
        if let Some(other_tex) = create_test_texture(&d3d, 16, 16, fmt, 1) {
            let err_fmt = d3d.update_texture_region(&other_tex, 0, 0, 8, 8, 8 * 4, &valid_buf);
            assert!(
                matches!(err_fmt, Err(PlatformError::InvalidArgument(_))),
                "non-BGRA8 format {fmt:?} must be rejected, got {err_fmt:?}"
            );
        }
    }

    // Multisampled BGRA8 texture (SampleDesc.Count > 1) must be rejected if supported.
    if let Some(msaa_tex) = create_test_texture(&d3d, 16, 16, DXGI_FORMAT_B8G8R8A8_UNORM, 4) {
        let err_msaa = d3d.update_texture_region(&msaa_tex, 0, 0, 8, 8, 8 * 4, &valid_buf);
        assert!(
            matches!(err_msaa, Err(PlatformError::InvalidArgument(_))),
            "MSAA texture (SampleDesc.Count > 1) must be rejected, got {err_msaa:?}"
        );
    }
}
