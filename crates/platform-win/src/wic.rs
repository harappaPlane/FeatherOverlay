use windows::Storage::Streams::{DataReader, IRandomAccessStreamReference};
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPRGBA, IWICBitmapScaler, IWICFormatConverter,
    IWICImagingFactory, IWICPalette, WICBitmapDitherTypeNone, WICBitmapInterpolationModeFant,
    WICBitmapPaletteTypeCustom, WICDecodeMetadataCacheOnDemand,
};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};

const MAX_WIC_BYTES: u64 = 8 * 1024 * 1024;
const MAX_WIC_TARGET_SIZE: u32 = 512;

/// Decodes a WinRT stream reference into a square `target_size` premultiplied RGBA8 buffer.
pub(crate) fn decode_stream_rgba_pm(
    stream_ref: &IRandomAccessStreamReference,
    target_size: u32,
) -> Option<Vec<u8>> {
    if target_size == 0 || target_size > MAX_WIC_TARGET_SIZE {
        return None;
    }
    let stream = stream_ref.OpenReadAsync().ok()?.get().ok()?;
    let size = stream.Size().ok()?;
    if size == 0 || size > MAX_WIC_BYTES {
        return None;
    }
    let reader = DataReader::CreateDataReader(&stream).ok()?;
    let required = u32::try_from(size).ok()?;
    reader.LoadAsync(required).ok()?.get().ok()?;
    let mut bytes = vec![0u8; usize::try_from(size).ok()?];
    reader.ReadBytes(&mut bytes).ok()?;
    decode_wic(&bytes, target_size)
}

/// Runs WIC decode -> scale -> `32bppPRGBA` conversion while `bytes` stays alive.
fn decode_wic(bytes: &[u8], target_size: u32) -> Option<Vec<u8>> {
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
                target_size,
                target_size,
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
        let stride = target_size * 4;
        let byte_len = usize::try_from(target_size * target_size * 4).ok()?;
        let mut out = vec![0u8; byte_len];
        converter
            .CopyPixels(std::ptr::null(), stride, &mut out)
            .ok()?;
        Some(out)
    }
}
