use std::ffi::c_void;
use std::sync::Arc;

use windows::Win32::Graphics::Direct3D11::ID3D11Texture2D;

use crate::capture::triple_buffer::TripleBufferSlot;
use crate::d3d::D3dContext;

/// Handle to the latest captured D3D11 texture acquired by the main thread.
///
/// Holds an [`Arc<TripleBufferSlot>`] alive so the underlying COM texture cannot
/// be freed while being submitted to OpenVR.
#[derive(Clone)]
pub struct CapturedTexture {
    slot: Arc<TripleBufferSlot>,
    texture_index: usize,
}

impl CapturedTexture {
    pub(crate) fn new(slot: Arc<TripleBufferSlot>, texture_index: usize) -> Self {
        Self {
            slot,
            texture_index,
        }
    }

    /// Returns a reference to the acquired `ID3D11Texture2D`.
    #[must_use]
    pub fn texture(&self) -> &ID3D11Texture2D {
        &self.slot.textures[self.texture_index]
    }

    /// Returns the raw COM pointer suitable for OpenVR `Texture_t::handle`.
    #[must_use]
    pub fn raw_ptr(&self) -> *mut c_void {
        D3dContext::texture_raw_ptr(self.texture())
    }

    /// Returns the captured frame dimensions `(width, height)`.
    #[must_use]
    pub fn size(&self) -> (u32, u32) {
        (self.slot.width, self.slot.height)
    }

    /// Returns the slot index (`0..3`) currently being displayed.
    #[must_use]
    pub const fn texture_index(&self) -> usize {
        self.texture_index
    }
}
