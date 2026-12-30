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
    match decode_stream_rgba_pm_inner(stream_ref, target_size) {
        Ok(pixels) => pixels,
        Err(err) => {
            log::debug!("[wic] stream decode failed: {err}");
            None
        }
    }
}

fn decode_stream_rgba_pm_inner(
    stream_ref: &IRandomAccessStreamReference,
    target_size: u32,
) -> windows::core::Result<Option<Vec<u8>>> {
    if target_size == 0 || target_size > MAX_WIC_TARGET_SIZE {
        return Ok(None);
    }
    let stream = stream_ref.OpenReadAsync()?.get()?;
    let size = stream.Size()?;
    if size == 0 || size > MAX_WIC_BYTES {
        return Ok(None);
    }
    let reader = DataReader::CreateDataReader(&stream)?;
    let (Ok(required), Ok(byte_count)) = (u32::try_from(size), usize::try_from(size)) else {
        return Ok(None);
    };
    reader.LoadAsync(required)?.get()?;
    let mut bytes = vec![0u8; byte_count];
    reader.ReadBytes(&mut bytes)?;
    let Some(byte_len) = target_size
        .checked_mul(target_size)
        .and_then(|px| px.checked_mul(4))
        .and_then(|len| usize::try_from(len).ok())
    else {
        return Ok(None);
    };
    decode_wic(&bytes, target_size, byte_len).map(Some)
}

/// Runs WIC decode -> scale -> `32bppPRGBA` conversion while `bytes` stays alive.
fn decode_wic(bytes: &[u8], target_size: u32, byte_len: usize) -> windows::core::Result<Vec<u8>> {
    // SAFETY: all COM pointers are valid WinRT/WIC interfaces owned by locals;
    // `bytes` outlives the WIC stream/decoder borrow for the entire function.
    unsafe {
        let factory: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let wic_stream = factory.CreateStream()?;
        wic_stream.InitializeFromMemory(bytes)?;
        let decoder = factory.CreateDecoderFromStream(
            &wic_stream,
            std::ptr::null(),
            WICDecodeMetadataCacheOnDemand,
        )?;
        let frame = decoder.GetFrame(0)?;
        let scaler: IWICBitmapScaler = factory.CreateBitmapScaler()?;
        scaler.Initialize(
            &frame,
            target_size,
            target_size,
            WICBitmapInterpolationModeFant,
        )?;
        let converter: IWICFormatConverter = factory.CreateFormatConverter()?;
        converter.Initialize(
            &scaler,
            &GUID_WICPixelFormat32bppPRGBA,
            WICBitmapDitherTypeNone,
            None::<&IWICPalette>,
            0.0,
            WICBitmapPaletteTypeCustom,
        )?;
        let stride = target_size * 4;
        let mut out = vec![0u8; byte_len];
        converter.CopyPixels(std::ptr::null(), stride, &mut out)?;
        Ok(out)
    }
}
