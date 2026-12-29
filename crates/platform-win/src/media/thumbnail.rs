use windows::Storage::Streams::IRandomAccessStreamReference;

use super::MEDIA_ARTWORK_SIZE;

/// Decodes a GSMTC thumbnail into a `60x60` premultiplied RGBA8 buffer.
pub(crate) fn decode_thumbnail_rgba_pm(
    thumb_ref: &IRandomAccessStreamReference,
) -> Option<Vec<u8>> {
    crate::wic::decode_stream_rgba_pm(thumb_ref, MEDIA_ARTWORK_SIZE)
}
