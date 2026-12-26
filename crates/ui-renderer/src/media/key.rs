use domain::{Language, ThemePalette, WristMediaHit};

use super::WristMediaRenderSnapshot;

pub(super) const ARTWORK_SIDE: u32 = 60;
pub(super) const ARTWORK_BYTES: usize = (ARTWORK_SIDE * ARTWORK_SIDE * 4) as usize;

const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

/// Hover/press categories that treat every `SeekBar(ratio)` position as one kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum HitKind {
    None,
    Prev,
    PlayPause,
    Next,
    SeekBar,
}

impl HitKind {
    const fn from_hit(hit: Option<WristMediaHit>) -> Self {
        match hit {
            None => Self::None,
            Some(WristMediaHit::Prev) => Self::Prev,
            Some(WristMediaHit::PlayPause) => Self::PlayPause,
            Some(WristMediaHit::Next) => Self::Next,
            Some(WristMediaHit::SeekBar(_)) => Self::SeekBar,
        }
    }
}

/// Everything that affects the upper row and full media surface except `position_secs`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct MediaVisualKey {
    generation: u64,
    has_session: bool,
    is_playing: bool,
    can_seek: bool,
    duration_secs: u32,
    hovered_kind: HitKind,
    pressed_kind: HitKind,
    language: Language,
    palette: ThemePalette,
    title_hash: u64,
    artist_hash: u64,
    artwork_some: bool,
    artwork_hash: u64,
}

fn fnv_bytes(mut hash: u64, bytes: &[u8]) -> u64 {
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn hash_text(text: &str) -> u64 {
    fnv_bytes(FNV_OFFSET, text.as_bytes())
}

fn hash_artwork(artwork: Option<&[u8]>) -> (bool, u64) {
    match artwork {
        None => (false, 0),
        Some(bytes) => {
            let hash = if bytes.len() == ARTWORK_BYTES {
                fnv_bytes(FNV_OFFSET, bytes)
            } else {
                bytes.len() as u64
            };
            (true, hash)
        }
    }
}

impl MediaVisualKey {
    pub(super) fn from_snapshot(
        snap: &WristMediaRenderSnapshot<'_>,
        palette: &ThemePalette,
    ) -> Self {
        let (artwork_some, artwork_hash) = hash_artwork(snap.artwork_rgba_pm);
        Self {
            generation: snap.generation,
            has_session: snap.has_session,
            is_playing: snap.is_playing,
            can_seek: snap.can_seek,
            duration_secs: snap.duration_secs,
            hovered_kind: HitKind::from_hit(snap.hovered),
            pressed_kind: HitKind::from_hit(snap.pressed),
            language: snap.language,
            palette: *palette,
            title_hash: hash_text(snap.title),
            artist_hash: hash_text(snap.artist),
            artwork_some,
            artwork_hash,
        }
    }
}
