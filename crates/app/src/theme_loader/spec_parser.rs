use domain::{Rgba8, ThemeName, ThemeSpec};
use serde::de::{MapAccess, Visitor};
use serde::{Deserialize, Deserializer};

struct OrderedThemes(Vec<(String, RawTheme)>);

impl<'de> Deserialize<'de> for OrderedThemes {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct OrderedVisitor;

        impl<'de> Visitor<'de> for OrderedVisitor {
            type Value = OrderedThemes;

            fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                formatter.write_str("a table of themes")
            }

            fn visit_map<A>(self, mut map: A) -> Result<Self::Value, A::Error>
            where
                A: MapAccess<'de>,
            {
                let mut entries = Vec::new();
                while let Some((name, theme)) = map.next_entry::<String, RawTheme>()? {
                    entries.push((name, theme));
                }
                Ok(OrderedThemes(entries))
            }
        }

        deserializer.deserialize_map(OrderedVisitor)
    }
}

#[derive(Deserialize)]
struct RawThemesFile {
    themes: OrderedThemes,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct RawTheme {
    panel_bg: Option<String>,
    surface: Option<String>,
    surface_muted: Option<String>,
    surface_hover: Option<String>,
    surface_pressed: Option<String>,
    border: Option<String>,
    border_hover: Option<String>,
    text_primary: Option<String>,
    text_secondary: Option<String>,
    accent: Option<String>,
    accent_text: Option<String>,
    warning: Option<String>,
    danger: Option<String>,
    laser: Option<String>,
    charging: Option<String>,
    glass_sheen_top: Option<String>,
    glass_sheen_bottom: Option<String>,
    glass_edge_top: Option<String>,
    glass_edge_bottom: Option<String>,
    text_shadow: Option<String>,
}

fn required(raw: Option<&str>, key: &str) -> Result<Rgba8, String> {
    let value = raw.ok_or_else(|| format!("missing required key `{key}`"))?;
    Rgba8::parse_hex(value).ok_or_else(|| format!("invalid hex for `{key}`: {value}"))
}

fn optional(raw: Option<&str>, key: &str) -> Result<Option<Rgba8>, String> {
    match raw {
        None => Ok(None),
        Some(value) => Rgba8::parse_hex(value)
            .map(Some)
            .ok_or_else(|| format!("invalid hex for `{key}`: {value}")),
    }
}

impl RawTheme {
    fn into_spec(self) -> Result<ThemeSpec, String> {
        Ok(ThemeSpec {
            panel_bg: required(self.panel_bg.as_deref(), "panel_bg")?,
            surface: required(self.surface.as_deref(), "surface")?,
            surface_muted: required(self.surface_muted.as_deref(), "surface_muted")?,
            border: required(self.border.as_deref(), "border")?,
            text_primary: required(self.text_primary.as_deref(), "text_primary")?,
            text_secondary: required(self.text_secondary.as_deref(), "text_secondary")?,
            accent: required(self.accent.as_deref(), "accent")?,
            accent_text: required(self.accent_text.as_deref(), "accent_text")?,
            warning: required(self.warning.as_deref(), "warning")?,
            danger: required(self.danger.as_deref(), "danger")?,
            surface_hover: optional(self.surface_hover.as_deref(), "surface_hover")?,
            surface_pressed: optional(self.surface_pressed.as_deref(), "surface_pressed")?,
            border_hover: optional(self.border_hover.as_deref(), "border_hover")?,
            laser: optional(self.laser.as_deref(), "laser")?,
            charging: optional(self.charging.as_deref(), "charging")?,
            glass_sheen_top: optional(self.glass_sheen_top.as_deref(), "glass_sheen_top")?,
            glass_sheen_bottom: optional(self.glass_sheen_bottom.as_deref(), "glass_sheen_bottom")?,
            glass_edge_top: optional(self.glass_edge_top.as_deref(), "glass_edge_top")?,
            glass_edge_bottom: optional(self.glass_edge_bottom.as_deref(), "glass_edge_bottom")?,
            text_shadow: optional(self.text_shadow.as_deref(), "text_shadow")?,
        })
    }
}

pub(super) fn parse_themes(content: &str) -> Result<Vec<(String, ThemeSpec)>, toml::de::Error> {
    let parsed: RawThemesFile = toml::from_str(content)?;
    let mut entries = Vec::new();
    for (name, raw) in parsed.themes.0 {
        if name.trim().is_empty() || ThemeName::from(&name).is_err() {
            log::warn!("[theme] skipping theme with invalid name `{name}`");
            continue;
        }
        match raw.into_spec() {
            Ok(spec) => entries.push((name, spec)),
            Err(err) => log::warn!("[theme] skipping theme `{name}`: {err}"),
        }
    }
    Ok(entries)
}
