use windows::Storage::Streams::{DataReader, IRandomAccessStreamReference};
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPRGBA, IWICBitmapScaler, IWICFormatConverter,
    IWICImagingFactory, IWICPalette, WICBitmapDitherTypeNone, WICBitmapInterpolationModeFant,
    WICBitmapPaletteTypeCustom, WICDecodeMetadataCacheOnDemand,
};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};

use super::MEDIA_ARTWORK_SIZE;

const MAX_THUMBNAIL_BYTES: u64 = 8 * 1024 * 1024;

/// Decodes a GSMTC thumbnail into a `60x60` premultiplied RGBA8 buffer.
pub(crate) fn decode_thumbnail_rgba_pm(
    thumb_ref: &IRandomAccessStreamReference,
) -> Option<Vec<u8>> {
    let stream = thumb_ref.OpenReadAsync().ok()?.get().ok()?;
    let size = stream.Size().ok()?;
    if size == 0 || size > MAX_THUMBNAIL_BYTES {
        return None;
    }
    let reader = DataReader::CreateDataReader(&stream).ok()?;
    let required = u32::try_from(size).ok()?;
    reader.LoadAsync(required).ok()?.get().ok()?;
    let mut bytes = vec![0u8; usize::try_from(size).ok()?];
    reader.ReadBytes(&mut bytes).ok()?;
    decode_wic(&bytes)
}

/// Runs WIC decode -> scale -> `32bppPRGBA` conversion while `bytes` stays alive.
fn decode_wic(bytes: &[u8]) -> Option<Vec<u8>> {
    // SAFETY: all COM pointers are valid WinRT/WIC interfaces owned by locals;
    // `bytes` outlives the WIC stream/decoder borrow for the entire function.
    unsafe {
        let factory: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let wic_stream = factory.CreateStream().ok()?;
        wic_stream.InitializeFromMemory(bytes).ok()?;
        let decoder = factory
            .CreateDecoderFromStream(
                &wic_stream,
                std::ptr::null(),
                WICDecodeMetadataCacheOnDemand,
            )
            .ok()?;
        let frame = decoder.GetFrame(0).ok()?;
        let scaler: IWICBitmapScaler = factory.CreateBitmapScaler().ok()?;
        scaler
            .Initialize(
                &frame,
                MEDIA_ARTWORK_SIZE,
                MEDIA_ARTWORK_SIZE,
                WICBitmapInterpolationModeFant,
            )
            .ok()?;
        let converter: IWICFormatConverter = factory.CreateFormatConverter().ok()?;
        converter
            .Initialize(
                &scaler,
                &GUID_WICPixelFormat32bppPRGBA,
                WICBitmapDitherTypeNone,
                None::<&IWICPalette>,
                0.0,
                WICBitmapPaletteTypeCustom,
            )
            .ok()?;
        let byte_len = (MEDIA_ARTWORK_SIZE * MEDIA_ARTWORK_SIZE * 4) as usize;
        let mut out = vec![0u8; byte_len];
        converter
            .CopyPixels(std::ptr::null(), MEDIA_ARTWORK_SIZE * 4, &mut out)
            .ok()?;
        Some(out)
    }
}
