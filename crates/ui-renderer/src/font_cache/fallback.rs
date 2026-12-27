use std::path::PathBuf;

use fontdue::{Font, FontSettings, Metrics};

const SYSTEM_FALLBACK_FILES: &[&str] = &[
    "malgun.ttf",
    "segoeui.ttf",
    "msyh.ttc",
    "msjh.ttc",
    "YuGothM.ttc",
    "meiryo.ttc",
    "seguisym.ttf",
    "seguiemj.ttf",
];

struct FallbackSlot {
    path: PathBuf,
    loaded: Option<Option<Font>>,
}

impl FallbackSlot {
    fn font(&mut self) -> Option<&Font> {
        let entry = self.loaded.get_or_insert_with(|| {
            let bytes = std::fs::read(&self.path).ok()?;
            Font::from_bytes(bytes, FontSettings::default()).ok()
        });
        entry.as_ref()
    }
}

/// Lazily loaded Windows system font chain used only when embedded fonts lack a glyph.
pub(super) struct FallbackFonts {
    slots: Vec<FallbackSlot>,
}

impl FallbackFonts {
    pub(super) fn system_default() -> Self {
        let windir = std::env::var_os("WINDIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
        let fonts_dir = windir.join("Fonts");
        let paths = SYSTEM_FALLBACK_FILES
            .iter()
            .map(|name| fonts_dir.join(name))
            .collect();
        Self::from_paths(paths)
    }

    pub(super) fn from_paths(paths: Vec<PathBuf>) -> Self {
        let slots = paths
            .into_iter()
            .map(|path| FallbackSlot { path, loaded: None })
            .collect();
        Self { slots }
    }

    pub(super) fn rasterize_fallback(&mut self, ch: char, px: f32) -> Option<(Metrics, Vec<u8>)> {
        for slot in &mut self.slots {
            if let Some(font) = slot.font()
                && font.lookup_glyph_index(ch) != 0
            {
                return Some(font.rasterize(ch, px));
            }
        }
        None
    }

    pub(super) fn has_glyph(&mut self, ch: char) -> bool {
        for slot in &mut self.slots {
            if let Some(font) = slot.font()
                && font.lookup_glyph_index(ch) != 0
            {
                return true;
            }
        }
        false
    }
}
