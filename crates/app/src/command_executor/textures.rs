use domain::OverlayId;
use platform_win::{D3dContext, PlatformResult};
use vr_openvr::{
    DirtyRect, KEYBOARD_TEX_HEIGHT, KEYBOARD_TEX_WIDTH, KeyboardRenderer, OverlayManager,
};
use windows::Win32::Graphics::Direct3D11::ID3D11Texture2D;

use crate::desktop_bar_ui::{DESKTOP_BAR_TEX_HEIGHT, DESKTOP_BAR_TEX_WIDTH, DesktopBarRenderer};
use crate::wrist_ui::{WRIST_TEX_HEIGHT, WRIST_TEX_WIDTH, WristUiRenderer};

/// Computes the starting byte offset of `(x, y)` in a packed BGRA8 buffer of width `tex_width`.
#[must_use]
pub const fn subregion_byte_offset(x: u32, y: u32, tex_width: u32) -> usize {
    ((y as usize) * (tex_width as usize) + (x as usize)) * 4
}

/// Computes the byte row stride for a packed BGRA8 buffer of width `tex_width`.
#[must_use]
pub const fn subregion_row_pitch(tex_width: u32) -> u32 {
    tex_width * 4
}

/// Allocates and uploads initial D3D11 BGRA8 textures for the keyboard, wrist watch,
/// and desktop control bar overlays.
pub fn create_ui_textures(
    d3d: &D3dContext,
    overlays: &OverlayManager,
    kb: &KeyboardRenderer,
    wrist: &WristUiRenderer,
    bar: &DesktopBarRenderer,
) -> PlatformResult<(ID3D11Texture2D, ID3D11Texture2D, ID3D11Texture2D)> {
    let kb_tex = d3d.create_bgra8_texture(
        KEYBOARD_TEX_WIDTH,
        KEYBOARD_TEX_HEIGHT,
        Some(kb.bgra_bytes()),
    )?;
    let wrist_tex =
        d3d.create_bgra8_texture(WRIST_TEX_WIDTH, WRIST_TEX_HEIGHT, Some(wrist.bgra_bytes()))?;
    let bar_tex = d3d.create_bgra8_texture(
        DESKTOP_BAR_TEX_WIDTH,
        DESKTOP_BAR_TEX_HEIGHT,
        Some(bar.bgra_bytes()),
    )?;
    submit_texture(overlays, OverlayId::Keyboard, &kb_tex);
    submit_texture(overlays, OverlayId::Wrist, &wrist_tex);
    submit_texture(overlays, OverlayId::DesktopBar, &bar_tex);
    Ok((kb_tex, wrist_tex, bar_tex))
}

/// Uploads a `DirtyRect` sub-region from `KeyboardRenderer` into D3D11 (`D3D11_BOX`)
/// and submits the updated texture to OpenVR.
pub fn upload_keyboard_rect(
    d3d: &D3dContext,
    overlays: &OverlayManager,
    texture: &ID3D11Texture2D,
    renderer: &KeyboardRenderer,
    dirty: DirtyRect,
) {
    let bytes = renderer.bgra_bytes();
    let offset = subregion_byte_offset(dirty.x, dirty.y, KEYBOARD_TEX_WIDTH);
    let pitch = subregion_row_pitch(KEYBOARD_TEX_WIDTH);
    if d3d
        .update_texture_region(
            texture,
            dirty.x,
            dirty.y,
            dirty.width,
            dirty.height,
            pitch,
            &bytes[offset..],
        )
        .is_ok()
    {
        submit_texture(overlays, OverlayId::Keyboard, texture);
    }
}

/// Uploads the full wrist UI BGRA8 buffer to D3D11 and submits it to OpenVR.
pub fn upload_wrist_full(
    d3d: &D3dContext,
    overlays: &OverlayManager,
    texture: &ID3D11Texture2D,
    bytes: &[u8],
) {
    if d3d
        .update_texture_region(
            texture,
            0,
            0,
            WRIST_TEX_WIDTH,
            WRIST_TEX_HEIGHT,
            subregion_row_pitch(WRIST_TEX_WIDTH),
            bytes,
        )
        .is_ok()
    {
        submit_texture(overlays, OverlayId::Wrist, texture);
    }
}

/// Uploads the full desktop control bar BGRA8 buffer to D3D11 and submits it to OpenVR.
pub fn upload_desktop_bar_full(
    d3d: &D3dContext,
    overlays: &OverlayManager,
    texture: &ID3D11Texture2D,
    bytes: &[u8],
) {
    if d3d
        .update_texture_region(
            texture,
            0,
            0,
            DESKTOP_BAR_TEX_WIDTH,
            DESKTOP_BAR_TEX_HEIGHT,
            subregion_row_pitch(DESKTOP_BAR_TEX_WIDTH),
            bytes,
        )
        .is_ok()
    {
        submit_texture(overlays, OverlayId::DesktopBar, texture);
    }
}

/// Submits a D3D11 texture owned by `CommandExecutor` to OpenVR.
pub fn submit_texture(overlays: &OverlayManager, id: OverlayId, tex: &ID3D11Texture2D) {
    let raw = D3dContext::texture_raw_ptr(tex);
    // SAFETY: `tex` is owned by `CommandExecutor` and remains alive while bound.
    let _ = unsafe { overlays.submit_d3d11_texture(id, raw) };
}
