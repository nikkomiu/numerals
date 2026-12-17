//! The user's own progressions, kept in `progressions.json` in the config folder (shared by the
//! plugin and the app), so they are there in every song. Progressions saved with one song live
//! in the song instead ([`numerals_model::Song::progressions`]).

use numerals_model::CustomProgression;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Default, Serialize, Deserialize)]
struct File {
    progressions: Vec<CustomProgression>,
}

pub fn path() -> PathBuf {
    crate::app::config_dir().join("progressions.json")
}

/// The saved progressions. A missing or unreadable file is an empty list.
pub fn load_from(path: &Path) -> Vec<CustomProgression> {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str::<File>(&s).ok())
        .map(|f| f.progressions)
        .unwrap_or_default()
}

/// Write the list, through a temporary file so a crash never leaves half a file.
pub fn save_to(path: &Path, list: &[CustomProgression]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let json = serde_json::to_string_pretty(&File {
        progressions: list.to_vec(),
    })
    .map_err(std::io::Error::other)?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, json)?;
    std::fs::rename(tmp, path)
}

pub fn load() -> Vec<CustomProgression> {
    load_from(&path())
}

pub fn save(list: &[CustomProgression]) -> std::io::Result<()> {
    save_to(&path(), list)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let dir = std::env::temp_dir().join(format!("numerals-lib-{}", std::process::id()));
        let p = dir.join("progressions.json");
        assert!(load_from(&p).is_empty());
        let list = vec![CustomProgression {
            name: "Lift".into(),
            chords: "I V vi IV".into(),
        }];
        save_to(&p, &list).unwrap();
        assert_eq!(load_from(&p), list);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
