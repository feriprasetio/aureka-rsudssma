//! Device-local v2 preferences. Only the declared choices can enter stored state.
use serde::Serialize;

pub const KEY: &str = "aureka:appearance:v2";
pub const LEGACY_SIZE: &str = "aureka-text-size";
pub const LEGACY_MOTION: &str = "aureka-motion";

pub struct Field {
    pub key: &'static str,
    pub label: &'static str,
    pub attribute: &'static str,
    pub default: &'static str,
    pub choices: &'static [(&'static str, &'static str)],
}

// Keep the controls, serialized keys and allowlist together.
macro_rules! preferences {
    ($($name:ident: ($key:literal, $label:literal, $attribute:literal, $default:literal, $choices:expr)),+ $(,)?) => {
        pub const FIELDS: &[Field] = &[
            $(Field { key: $key, label: $label, attribute: $attribute, default: $default, choices: $choices }),+
        ];

        #[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
        pub struct Appearance {
            $(#[serde(rename = $key)] $name: &'static str),+
        }

        impl Default for Appearance {
            fn default() -> Self {
                Self { $($name: $default),+ }
            }
        }

        impl Appearance {
            pub fn value(self, key: &str) -> &'static str {
                match key { $($key => self.$name,)+ _ => "" }
            }

            pub fn set(&mut self, key: &str, value: &str) -> bool {
                let Some(field) = FIELDS.iter().find(|f| f.key == key) else { return false };
                let Some(&(choice, _)) = field.choices.iter().find(|(id, _)| *id == value) else { return false };
                match key { $($key => self.$name = choice,)+ _ => return false }
                true
            }
        }
    }
}

preferences! {
    text_size: ("textSize", "Ukuran teks", "data-aureka-text-size", "m", &[
            ("xs", "Sangat kecil"),
            ("s", "Kecil"),
            ("m", "Normal"),
            ("l", "Besar"),
        ]),
    density: ("density", "Kepadatan ruang kerja", "data-aureka-density", "comfortable", &[
            ("compact", "Ringkas"),
            ("comfortable", "Nyaman"),
            ("spacious", "Lapang"),
        ]),
    table_density: ("tableDensity", "Kepadatan tabel", "data-aureka-table-density", "regular", &[
            ("compact", "Ringkas"),
            ("regular", "Normal"),
            ("relaxed", "Lapang"),
        ]),
    reading_width: ("readingWidth", "Lebar baca", "data-aureka-reading-width", "fluid", &[("fluid", "Penuh"), ("focused", "Fokus")]),
    motion: ("motion", "Animasi", "data-aureka-motion", "on", &[("on", "Aktif"), ("off", "Nonaktif")]),
    surface: ("surface", "Latar ruang kerja", "data-aureka-surface", "canvas", &[("canvas", "Kanvas"), ("soft", "Lembut")]),
    material: ("material", "Material", "data-aureka-material", "acrylic", &[
            ("solid", "Solid"),
            ("acrylic", "Akrilik"),
            ("aurora", "Aurora"),
        ]),
    contrast: ("contrast", "Kontras", "data-aureka-contrast", "standard", &[("standard", "Standar"), ("high", "Tinggi")]),
    dividers: ("dividers", "Pemisah", "data-aureka-dividers", "subtle", &[("subtle", "Halus"), ("none", "Tanpa garis")]),
    header: ("header", "Header", "data-aureka-header", "minimal", &[("minimal", "Minimal"), ("standard", "Standar")]),
}

impl Appearance {
    /// A nonempty v2 record takes precedence even when malformed. Never revive stale keys.
    pub fn read<E>(
        mut get: impl FnMut(&str) -> Result<Option<String>, E>,
        parse: impl FnOnce(&str) -> Self,
    ) -> Self {
        match get(KEY) {
            Ok(Some(raw)) if !raw.is_empty() => parse(&raw),
            Err(_) => Self::default(),
            _ => {
                let (Ok(size), Ok(motion)) = (get(LEGACY_SIZE), get(LEGACY_MOTION)) else {
                    return Self::default();
                };
                let mut prefs = Self::default();
                if matches!(size.as_deref(), Some("besar" | "sangat-besar")) {
                    prefs.text_size = "l";
                }
                if motion.as_deref() == Some("off") {
                    prefs.motion = "off";
                }
                prefs
            }
        }
    }
}
