use std::sync::Arc;
use std::sync::atomic::Ordering;

use windows::Graphics::Capture::Direct3D11CaptureFramePool;
use windows::Graphics::DirectX::DirectXPixelFormat;
use windows::Graphics::SizeInt32;
use windows::Win32::Graphics::Direct3D11::{D3D11_BOX, D3D11_TEXTURE2D_DESC, ID3D11Texture2D};
use windows::Win32::System::WinRT::Direct3D11::IDirect3DDxgiInterfaceAccess;
use windows::core::Interface;

use crate::capture::frame_compat::{
    is_surface_compatible, needs_subresource_copy, should_skip_frame,
};
use crate::capture::frame_handler::{FrameGuard, FrameSink, ProducerState};
use crate::capture::triple_buffer::{CaptureSlot, TripleBufferSlot};

pub(crate) fn process_frame(
    sink: &FrameSink,
    pool: &Direct3D11CaptureFramePool,
    guard: FrameGuard,
    state: &mut ProducerState,
) {
    let now_ns = state.epoch.elapsed().as_nanos() as u64;
    let fps = sink.capture_fps.load(Ordering::Relaxed);
    let paused = sink.paused.load(Ordering::Acquire);
    if should_skip_frame(paused, state.last_copy_ns, now_ns, fps) {
        return;
    }
    let size = match guard.0.ContentSize() {
        Ok(size) => size,
        Err(err) => {
            log::warn!("[capture] Direct3D11CaptureFrame::ContentSize failed: {err}");
            return;
        }
    };
    let (Ok(content_w), Ok(content_h)) = (u32::try_from(size.Width), u32::try_from(size.Height))
    else {
        log::warn!(
            "[capture] invalid frame dimensions: {}x{}",
            size.Width,
            size.Height
        );
        return;
    };
    if content_w == 0 || content_h == 0 {
        return;
    }
    let slot_wrap = sink.slot_store.load_full();
    let Some(slot) = slot_wrap.as_triple() else {
        return;
    };
    if (content_w, content_h) != (slot.width, slot.height) {
        // WGC requires closing the active frame BEFORE calling `FramePool::Recreate`.
        drop(guard);
        if sink.stopped.load(Ordering::Acquire) {
            return;
        }
        if let Err(err) = pool.Recreate(
            sink.d3d.winrt_device(),
            DirectXPixelFormat::B8G8R8A8UIntNormalized,
            2,
            SizeInt32 {
                Width: size.Width,
                Height: size.Height,
            },
        ) {
            log::warn!(
                "[capture] FramePool::Recreate({}x{}) failed: {err}",
                size.Width,
                size.Height
            );
            return;
        }
        let resized = match TripleBufferSlot::new(&sink.d3d, content_w, content_h) {
            Ok(resized) => resized,
            Err(err) => {
                log::warn!(
                    "[capture] TripleBufferSlot::new({content_w}x{content_h}) failed: {err}"
                );
                return;
            }
        };
        if sink.stopped.load(Ordering::Acquire) {
            return;
        }
        sink.slot_store.swap(Arc::new(CaptureSlot::ready(resized)));
        return;
    }
    let surface = match guard.0.Surface() {
        Ok(surface) => surface,
        Err(err) => {
            log::warn!("[capture] Direct3D11CaptureFrame::Surface failed: {err}");
            return;
        }
    };
    let access = match surface.cast::<IDirect3DDxgiInterfaceAccess>() {
        Ok(access) => access,
        Err(err) => {
            log::warn!("[capture] cast<IDirect3DDxgiInterfaceAccess> failed: {err}");
            return;
        }
    };
    // SAFETY: `GetInterface` returns an AddRef'd `ID3D11Texture2D` for the capture surface.
    let src_tex = match unsafe { access.GetInterface::<ID3D11Texture2D>() } {
        Ok(tex) => tex,
        Err(err) => {
            log::warn!("[capture] GetInterface<ID3D11Texture2D> failed: {err}");
            return;
        }
    };
    let mut desc = D3D11_TEXTURE2D_DESC::default();
    // SAFETY: `desc` is a valid, writable `D3D11_TEXTURE2D_DESC`.
    unsafe { src_tex.GetDesc(&mut desc) };

    // Frames from the pre-Recreate pool keep the old size: skip them without
    // touching `last_copy_ns` so the first new-size frame copies immediately.
    if !is_surface_compatible(
        desc.Width,
        desc.Height,
        desc.Format,
        slot.width,
        slot.height,
    ) {
        return;
    }

    if sink.stopped.load(Ordering::Acquire) {
        return;
    }

    let write_idx = slot.write_index();
    // SAFETY: `d3d` has `ID3D11Multithread` protection enabled, size/format were
    // verified, and the source box lies within the source surface.
    unsafe {
        if needs_subresource_copy(desc.Width, desc.Height, slot.width, slot.height) {
            let src_box = D3D11_BOX {
                left: 0,
                top: 0,
                front: 0,
                right: slot.width,
                bottom: slot.height,
                back: 1,
            };
            sink.d3d.context().CopySubresourceRegion(
                &slot.textures[write_idx],
                0,
                0,
                0,
                0,
                &src_tex,
                0,
                Some(&src_box),
            );
        } else {
            sink.d3d
                .context()
                .CopyResource(&slot.textures[write_idx], &src_tex);
        }
        sink.d3d.context().Flush();
    }
    slot.commit_write();
    state.last_copy_ns = Some(now_ns);
}
