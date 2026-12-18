//! The user's theme: colours and a few look-and-feel knobs, saved with the layout preferences.
//! The editor turns it into the palette it draws with (`editor::theme`).
//!
//! Themes can also be saved by name, one JSON file each in [`themes_dir`], so they are easy to
//! share: copy a file into someone else's folder and it is listed in their Theme settings.

use egui::Color32;

/// A colour as `#rrggbb` in settings files.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb(pub Color32);

impl Rgb {
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Rgb(Color32::from_rgb(r, g, b))
    }
}

impl serde::Serialize for Rgb {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&format!(
            "#{:02x}{:02x}{:02x}",
            self.0.r(),
            self.0.g(),
            self.0.b()
        ))
    }
}

impl<'de> serde::Deserialize<'de> for Rgb {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        let h = s.trim().trim_start_matches('#');
        let v = u32::from_str_radix(h, 16)
            .ok()
            .filter(|_| h.len() == 6)
            .ok_or_else(|| serde::de::Error::custom(format!("not a #rrggbb colour: {s}")))?;
        Ok(Rgb::new((v >> 16) as u8, (v >> 8) as u8, v as u8))
    }
}

/// Everything the look is made of. Saved with the layout preferences; the presets are
/// [`Theme::PRESETS`].
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Theme {
    /// The theme's name: a built-in preset's, or a saved theme's (see [`saved`]).
    pub preset: String,
    /// The primary colour; the lighter and darker steps are mixed from it.
    pub accent: Rgb,
    pub background: Rgb,
    pub surface: Rgb,
    pub surface_2: Rgb,
    pub surface_3: Rgb,
    pub border: Rgb,
    pub text: Rgb,
    pub text_muted: Rgb,
    pub text_faint: Rgb,
    pub success: Rgb,
    pub danger: Rgb,
    pub warning: Rgb,
    pub cursor: Rgb,
    pub playhead: Rgb,
    pub hover_palette: Rgb,
    pub hover_main: Rgb,
    /// Chord colours for scale degrees 1-7.
    pub chords: [Rgb; 7],
    /// The melody grid's 1-7 rows; `None` uses the chord colours.
    pub melody: Option<[Rgb; 7]>,
    /// 0 is grey, 1 as picked, up to 2.
    pub saturation: f32,
    /// 0.5 to 1.5.
    pub brightness: f32,
    /// How solid the glass panels (the inspector, menus, popups) are: 0.3 to 1.
    pub overlay_opacity: f32,
    /// How strongly chord colours shade the melody grid: 0 to 2.
    pub shading: f32,
    /// Animation speed: 0 turns animations off, 1 is normal, 2 twice as fast.
    pub animation: f32,
    /// Draw the piano with dark keys instead of light ones; `None` follows the background. See
    /// [`Theme::dark_piano`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub piano_dark: Option<bool>,
}

const NUMERALS_CHORDS: [Rgb; 7] = [
    Rgb::new(0xDC, 0x35, 0x45),
    Rgb::new(0xFD, 0x7E, 0x14),
    Rgb::new(0xFF, 0xC1, 0x07),
    Rgb::new(0x19, 0x87, 0x54),
    Rgb::new(0x0D, 0x6E, 0xFD),
    Rgb::new(0x66, 0x10, 0xF2),
    Rgb::new(0xD6, 0x33, 0x84),
];

impl Default for Theme {
    fn default() -> Self {
        Theme::numerals()
    }
}

impl Theme {
    pub const PRESETS: [&'static str; 4] = ["Numerals", "Midnight", "Graphite", "Pastel"];

    /// The original look: purple, with a slight purple tint in the darks.
    pub fn numerals() -> Self {
        Theme {
            preset: "Numerals".into(),
            accent: Rgb::new(0x6F, 0x42, 0xC1),
            background: Rgb::new(0x0F, 0x0E, 0x14),
            surface: Rgb::new(0x16, 0x14, 0x1D),
            surface_2: Rgb::new(0x1E, 0x1B, 0x28),
            surface_3: Rgb::new(0x28, 0x24, 0x36),
            border: Rgb::new(0x32, 0x2D, 0x42),
            text: Rgb::new(0xEC, 0xE9, 0xF4),
            text_muted: Rgb::new(0xA3, 0x9D, 0xB8),
            text_faint: Rgb::new(0x6E, 0x68, 0x84),
            success: Rgb::new(0x19, 0x87, 0x54),
            danger: Rgb::new(0xDC, 0x35, 0x45),
            warning: Rgb::new(0xFF, 0xC1, 0x07),
            cursor: Rgb::new(0x0D, 0xCA, 0xF0),
            playhead: Rgb::new(0xFF, 0xC1, 0x07),
            hover_palette: Rgb::new(0xFF, 0x7A, 0xC6),
            hover_main: Rgb::new(0x2E, 0xE6, 0xB6),
            chords: NUMERALS_CHORDS,
            melody: None,
            saturation: 1.0,
            brightness: 1.0,
            overlay_opacity: 0.69,
            shading: 1.0,
            animation: 1.0,
            piano_dark: None,
        }
    }

    pub fn preset(name: &str) -> Self {
        let base = Theme::numerals();
        match name {
            "Midnight" => Theme {
                preset: name.into(),
                accent: Rgb::new(0x3B, 0x6E, 0xF0),
                background: Rgb::new(0x0B, 0x0F, 0x18),
                surface: Rgb::new(0x11, 0x17, 0x24),
                surface_2: Rgb::new(0x18, 0x20, 0x31),
                surface_3: Rgb::new(0x21, 0x2B, 0x40),
                border: Rgb::new(0x2A, 0x36, 0x4E),
                text: Rgb::new(0xE6, 0xEC, 0xF7),
                text_muted: Rgb::new(0x98, 0xA6, 0xC2),
                text_faint: Rgb::new(0x62, 0x70, 0x8E),
                cursor: Rgb::new(0x5E, 0xE6, 0xFF),
                ..base
            },
            "Graphite" => Theme {
                preset: name.into(),
                accent: Rgb::new(0xF0, 0x8A, 0x24),
                background: Rgb::new(0x10, 0x10, 0x10),
                surface: Rgb::new(0x17, 0x17, 0x17),
                surface_2: Rgb::new(0x1F, 0x1F, 0x1F),
                surface_3: Rgb::new(0x2A, 0x2A, 0x2A),
                border: Rgb::new(0x36, 0x36, 0x36),
                text: Rgb::new(0xEE, 0xEE, 0xEE),
                text_muted: Rgb::new(0xA8, 0xA8, 0xA8),
                text_faint: Rgb::new(0x70, 0x70, 0x70),
                ..base
            },
            "Pastel" => Theme {
                preset: name.into(),
                accent: Rgb::new(0xB4, 0x8E, 0xF0),
                chords: [
                    Rgb::new(0xF2, 0x8B, 0x94),
                    Rgb::new(0xF7, 0xB2, 0x7A),
                    Rgb::new(0xF5, 0xD9, 0x7A),
                    Rgb::new(0x8C, 0xD6, 0xA8),
                    Rgb::new(0x86, 0xB6, 0xF5),
                    Rgb::new(0xA9, 0x93, 0xF2),
                    Rgb::new(0xEE, 0x9A, 0xC8),
                ],
                ..base
            },
            _ => base,
        }
    }
}

impl Theme {
    /// Whether the piano has dark keys: as chosen, or else when the background is dark.
    pub fn dark_piano(&self) -> bool {
        self.piano_dark.unwrap_or_else(|| {
            let c = self.background.0;
            // Perceived brightness, on a scale of 0 to 255.
            (299 * u32::from(c.r()) + 587 * u32::from(c.g()) + 114 * u32::from(c.b())) / 1000 < 128
        })
    }

    /// Whether `name` is one of the built-in presets (which saved themes cannot replace).
    pub fn is_builtin(name: &str) -> bool {
        Self::PRESETS
            .iter()
            .any(|p| p.eq_ignore_ascii_case(name.trim()))
    }
}

/// The folder of saved themes: `themes` beside the settings file.
pub fn themes_dir() -> std::path::PathBuf {
    crate::app::config_dir().join("themes")
}

/// A theme file in [`themes_dir`].
#[derive(Debug, Clone, PartialEq)]
pub struct SavedTheme {
    pub path: std::path::PathBuf,
    pub theme: Theme,
}

/// What [`saved`] found: the themes, and the files it could not read.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SavedThemes {
    pub themes: Vec<SavedTheme>,
    pub unreadable: Vec<String>,
}

/// The saved themes, by name. A file without a name is named after the file.
pub fn saved() -> SavedThemes {
    saved_in(&themes_dir())
}

fn saved_in(dir: &std::path::Path) -> SavedThemes {
    let mut out = SavedThemes::default();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return out;
    };
    for e in entries.flatten() {
        let path = e.path();
        if path.extension().and_then(|x| x.to_str()) != Some("json") {
            continue;
        }
        let file = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let parsed = std::fs::read_to_string(&path)
            .ok()
            .and_then(|t| serde_json::from_str::<Theme>(&t).ok());
        match parsed {
            Some(mut theme) => {
                if theme.preset.trim().is_empty() || Theme::is_builtin(&theme.preset) {
                    theme.preset = path
                        .file_stem()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default();
                }
                out.themes.push(SavedTheme { path, theme });
            }
            None => out.unreadable.push(file),
        }
    }
    out.themes.sort_by_key(|t| t.theme.preset.to_lowercase());
    out.unreadable.sort();
    out
}

/// A file name for a theme name: letters, digits and dashes.
pub fn file_name(name: &str) -> String {
    let mut s = String::new();
    for c in name.trim().chars() {
        if c.is_alphanumeric() {
            s.extend(c.to_lowercase());
        } else if !s.ends_with('-') && !s.is_empty() {
            s.push('-');
        }
    }
    let s = s.trim_end_matches('-');
    format!("{}.json", if s.is_empty() { "theme" } else { s })
}

/// Save `theme` under its name, replacing a saved theme of the same name.
pub fn save(theme: &Theme) -> std::io::Result<std::path::PathBuf> {
    save_in(&themes_dir(), theme)
}

fn save_in(dir: &std::path::Path, theme: &Theme) -> std::io::Result<std::path::PathBuf> {
    std::fs::create_dir_all(dir)?;
    // Keep the file a theme of this name already has, even if it was named another way.
    let existing = saved_in(dir)
        .themes
        .into_iter()
        .find(|t| t.theme.preset.eq_ignore_ascii_case(theme.preset.trim()))
        .map(|t| t.path);
    let path = existing.unwrap_or_else(|| dir.join(file_name(&theme.preset)));
    std::fs::write(&path, to_json(theme)?)?;
    Ok(path)
}

/// Give a saved theme another name, moving its file to match. Refuses to overwrite another
/// file.
pub fn rename(saved: &SavedTheme, name: &str) -> std::io::Result<std::path::PathBuf> {
    let file = file_name(name);
    let old = saved
        .path
        .file_name()
        .map(|n| n.to_string_lossy().to_lowercase());
    // A change of case only keeps the file: some file systems see both names as one.
    let path = if old.as_deref() == Some(file.to_lowercase().as_str()) {
        saved.path.clone()
    } else {
        saved.path.with_file_name(&file)
    };
    if path != saved.path && path.exists() {
        return Err(std::io::Error::other(format!("{file} already exists")));
    }
    let mut theme = saved.theme.clone();
    theme.preset = name.trim().to_string();
    std::fs::write(&path, to_json(&theme)?)?;
    if path != saved.path {
        std::fs::remove_file(&saved.path)?;
    }
    Ok(path)
}

/// A theme as the text of a theme file.
pub fn to_json(theme: &Theme) -> std::io::Result<String> {
    let json = serde_json::to_string_pretty(theme).map_err(std::io::Error::other)?;
    Ok(json + "\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_files() {
        assert_eq!(file_name("Late Night  Blue!"), "late-night-blue.json");
        assert_eq!(file_name("  "), "theme.json");
        assert_eq!(file_name("Ünïcode"), "ünïcode.json");
    }

    #[test]
    fn renames_without_overwriting() {
        let dir = std::env::temp_dir().join(format!("numerals-rename-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut t = Theme::preset("Midnight");
        for name in ["Ocean", "Reef"] {
            t.preset = name.into();
            save_in(&dir, &t).unwrap();
        }
        let ocean = saved_in(&dir).themes.remove(0);
        assert!(rename(&ocean, "Reef").is_err());
        let path = rename(&ocean, "Deep Sea").unwrap();
        assert_eq!(path, dir.join("deep-sea.json"));
        assert!(!ocean.path.exists());
        let names: Vec<String> = saved_in(&dir)
            .themes
            .into_iter()
            .map(|t| t.theme.preset)
            .collect();
        assert_eq!(names, ["Deep Sea", "Reef"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn piano_follows_the_background_until_chosen() {
        for name in Theme::PRESETS {
            assert!(Theme::preset(name).dark_piano(), "{name}");
        }
        let mut t = Theme::numerals();
        t.background = Rgb::new(0xF4, 0xF2, 0xF8);
        assert!(!t.dark_piano());
        t.piano_dark = Some(true);
        assert!(t.dark_piano());
        // Settings saved before this stored `dark_piano: false` whether or not it was chosen.
        let old: Theme = serde_json::from_str(r#"{"dark_piano": false}"#).unwrap();
        assert!(old.dark_piano());
    }

    #[test]
    fn saves_lists_and_replaces() {
        let dir = std::env::temp_dir().join(format!("numerals-themes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut t = Theme::preset("Midnight");
        t.preset = "Ocean".into();
        let p1 = save_in(&dir, &t).unwrap();
        t.saturation = 0.5;
        let p2 = save_in(&dir, &t).unwrap();
        assert_eq!(p1, p2);
        std::fs::write(dir.join("broken.json"), "{ nope").unwrap();
        std::fs::write(dir.join("Shared.json"), r##"{"accent": "#ff0000"}"##).unwrap();
        let s = saved_in(&dir);
        let names: Vec<_> = s.themes.iter().map(|t| t.theme.preset.as_str()).collect();
        assert_eq!(names, ["Ocean", "Shared"]);
        assert_eq!(s.themes[0].theme.saturation, 0.5);
        // Missing fields come from the default theme.
        assert_eq!(s.themes[1].theme.accent, Rgb::new(0xff, 0, 0));
        assert_eq!(s.themes[1].theme.text, Theme::numerals().text);
        assert_eq!(s.unreadable, ["broken.json"]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
