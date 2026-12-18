use std::ffi::c_void;

use windows::Win32::Graphics::Direct3D11::{
    D3D11_BIND_SHADER_RESOURCE, D3D11_BOX, D3D11_SUBRESOURCE_DATA, D3D11_TEXTURE2D_DESC,
    D3D11_USAGE_DEFAULT, ID3D11Texture2D,
};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC};
use windows::core::Interface;

use crate::d3d::D3dContext;
use crate::error::{PlatformError, PlatformResult};

impl D3dContext {
    /// Creates a `DXGI_FORMAT_B8G8R8A8_UNORM` 2D texture suitable for OpenVR overlay
    /// submission and optional initial CPU pixel upload (e.g. keyboard / wrist UI).
    pub fn create_bgra8_texture(
        &self,
        width: u32,
        height: u32,
        initial_data: Option<&[u8]>,
    ) -> PlatformResult<ID3D11Texture2D> {
        if width == 0 || height == 0 {
            return Err(PlatformError::InvalidArgument(
                "texture dimensions must be non-zero",
            ));
        }

        let row_pitch = width
            .checked_mul(4)
            .ok_or(PlatformError::InvalidArgument("texture row pitch overflow"))?;
        let required_bytes = (row_pitch as usize)
            .checked_mul(height as usize)
            .ok_or(PlatformError::InvalidArgument("texture byte size overflow"))?;

        let subresource = match initial_data {
            Some(bytes) => {
                if bytes.len() < required_bytes {
                    return Err(PlatformError::InvalidArgument(
                        "initial BGRA8 texture data is smaller than width * height * 4",
                    ));
                }
                Some(D3D11_SUBRESOURCE_DATA {
                    pSysMem: bytes.as_ptr().cast::<c_void>(),
                    SysMemPitch: row_pitch,
                    SysMemSlicePitch: 0,
                })
            }
            None => None,
        };

        let desc = D3D11_TEXTURE2D_DESC {
            Width: width,
            Height: height,
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
            CPUAccessFlags: 0,
            MiscFlags: 0,
        };

        let mut texture: Option<ID3D11Texture2D> = None;
        // SAFETY: `desc` and optional `subresource` point to valid memory for the
        // duration of `CreateTexture2D`.
        unsafe {
            self.device()
                .CreateTexture2D(
                    &desc,
                    subresource.as_ref().map(|s| s as *const _),
                    Some(&mut texture),
                )
                .map_err(|err| PlatformError::d3d("CreateTexture2D", err))?;
        }

        texture.ok_or(PlatformError::InvalidArgument(
            "CreateTexture2D returned null texture",
        ))
    }

    /// Uploads a rectangular BGRA8 sub-region into `texture` via `UpdateSubresource`
    /// with a `D3D11_BOX` (used for differential keyboard and wrist UI redraws).
    #[allow(clippy::too_many_arguments)]
    pub fn update_texture_region(
        &self,
        texture: &ID3D11Texture2D,
        x: u32,
        y: u32,
        width: u32,
        height: u32,
        row_pitch: u32,
        data: &[u8],
    ) -> PlatformResult<()> {
        if width == 0 || height == 0 {
            return Err(PlatformError::InvalidArgument(
                "update region dimensions must be non-zero",
            ));
        }
        let min_row_bytes = width
            .checked_mul(4)
            .ok_or(PlatformError::InvalidArgument("row byte width overflow"))?;
        if row_pitch < min_row_bytes {
            return Err(PlatformError::InvalidArgument(
                "row_pitch must be at least width * 4",
            ));
        }
        let right = x
            .checked_add(width)
            .ok_or(PlatformError::InvalidArgument("D3D11_BOX right overflow"))?;
        let bottom = y
            .checked_add(height)
            .ok_or(PlatformError::InvalidArgument("D3D11_BOX bottom overflow"))?;

        let required = (row_pitch as usize)
            .checked_mul((height - 1) as usize)
            .and_then(|v| v.checked_add(min_row_bytes as usize))
            .ok_or(PlatformError::InvalidArgument("data length overflow"))?;
        if data.len() < required {
            return Err(PlatformError::InvalidArgument(
                "source buffer too small for D3D11_BOX region",
            ));
        }

        let mut desc = D3D11_TEXTURE2D_DESC::default();
        // SAFETY: `desc` is a valid, writable `D3D11_TEXTURE2D_DESC` and `texture` is a valid COM object.
        unsafe { texture.GetDesc(&mut desc) };
        if desc.Format != DXGI_FORMAT_B8G8R8A8_UNORM {
            return Err(PlatformError::InvalidArgument(
                "target texture must use DXGI_FORMAT_B8G8R8A8_UNORM",
            ));
        }
        if desc.SampleDesc.Count != 1 {
            return Err(PlatformError::InvalidArgument(
                "target texture must have SampleDesc.Count == 1",
            ));
        }
        if right > desc.Width || bottom > desc.Height {
            return Err(PlatformError::InvalidArgument(
                "D3D11_BOX region exceeds target texture dimensions",
            ));
        }

        let dst_box = D3D11_BOX {
            left: x,
            top: y,
            front: 0,
            right,
            bottom,
            back: 1,
        };

        // SAFETY: `data` has been verified to cover `(height - 1) * row_pitch + width * 4`
        // bytes, and `texture` is a valid `ID3D11Texture2D`.
        unsafe {
            self.context().UpdateSubresource(
                texture,
                0,
                Some(&dst_box),
                data.as_ptr().cast::<c_void>(),
                row_pitch,
                0,
            );
        }
        Ok(())
    }

    /// Returns the raw COM pointer of a D3D11 texture for OpenVR `Texture_t::handle`.
    #[must_use]
    pub fn texture_raw_ptr(texture: &ID3D11Texture2D) -> *mut c_void {
        texture.as_raw()
    }
}
