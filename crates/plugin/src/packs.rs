//! Sound packs: General MIDI SoundFont (.sf2) files in the packs folder.
//!
//! Three free packs can be downloaded from Settings, each from its own source over HTTPS. Any
//! other `.sf2` file put in the folder shows up too. The chosen pack is loaded on a background
//! thread and handed to the audio thread as a ready synthesizer (see [`crate::soundfont`]).
//!
//! The browser has no folder or threads; [`web`] keeps its packs instead.

use crate::shared::Shared;
use crate::soundfont::make_synth;
use parking_lot::Mutex;
use rustysynth::SoundFont;
#[cfg(not(target_arch = "wasm32"))]
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

#[cfg(target_arch = "wasm32")]
pub mod web;

/// A pack that can be downloaded.
#[derive(Debug)]
pub struct KnownPack {
    /// The file name without `.sf2`, also the pack's id.
    pub id: &'static str,
    pub name: &'static str,
    pub about: &'static str,
    pub url: &'static str,
    /// The expected size in bytes; a download of another size is rejected.
    pub size: u64,
    pub licence: &'static str,
    pub homepage: &'static str,
    /// Whether a web page may download it: its server has to allow requests from other sites.
    pub in_browser: bool,
}

pub const KNOWN: [KnownPack; 3] = [
    KnownPack {
        id: "GeneralUser-GS",
        name: "GeneralUser GS",
        about: "Small and balanced, by S. Christian Collins. A good first pack.",
        url: "https://raw.githubusercontent.com/mrbumpy409/GeneralUser-GS/main/GeneralUser-GS.sf2",
        size: 32_319_396,
        licence: "GeneralUser GS License v2.0 (free to use)",
        homepage: "https://github.com/mrbumpy409/GeneralUser-GS",
        in_browser: true,
    },
    KnownPack {
        id: "FluidR3_GM",
        name: "FluidR3 GM",
        about: "The classic Fluid pack by Frank Wen, from the PianoBooster mirror.",
        url: "https://github.com/pianobooster/fluid-soundfont/releases/download/v3.1/FluidR3_GM.sf2",
        size: 148_398_306,
        licence: "MIT",
        homepage: "https://github.com/pianobooster/fluid-soundfont",
        in_browser: false,
    },
    KnownPack {
        id: "MuseScore_General",
        name: "MuseScore General",
        about: "Large and detailed, by S. Christian Collins for MuseScore.",
        url: "https://ftp.osuosl.org/pub/musescore/soundfont/MuseScore_General/MuseScore_General.sf2",
        size: 215_614_036,
        licence: "MIT",
        homepage: "https://musescore.org/en/handbook/3/soundfonts-and-sfz-files",
        in_browser: false,
    },
];

/// The folder sound packs live in: in the settings folder on macOS, Windows and Android (whose
/// app has no home folder), in the data folder on Linux. `NUMERALS_CONFIG_DIR` moves it with the
/// settings.
pub fn packs_dir() -> PathBuf {
    if std::env::var_os("NUMERALS_CONFIG_DIR").is_some()
        || cfg!(any(
            target_os = "macos",
            target_os = "windows",
            target_os = "android",
            target_os = "ios"
        ))
    {
        return crate::app::config_dir().join("SoundFonts");
    }
    std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            std::env::var_os("HOME")
                .map(PathBuf::from)
                .unwrap_or_default()
                .join(".local/share")
        })
        .join("numerals/soundfonts")
}

/// A pack in the folder, or one that can be downloaded.
#[derive(Debug, Clone)]
pub struct PackInfo {
    pub id: String,
    pub name: String,
    pub path: PathBuf,
    pub installed: bool,
    pub known: Option<&'static KnownPack>,
}

/// The known packs (installed or not), then any other `.sf2` files in the folder.
#[cfg(not(target_arch = "wasm32"))]
pub fn list() -> Vec<PackInfo> {
    let dir = packs_dir();
    let mut out: Vec<PackInfo> = KNOWN
        .iter()
        .map(|k| {
            let path = dir.join(format!("{}.sf2", k.id));
            PackInfo {
                id: k.id.into(),
                name: k.name.into(),
                installed: path.is_file(),
                path,
                known: Some(k),
            }
        })
        .collect();
    let mut others: Vec<PackInfo> = std::fs::read_dir(&dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("sf2")))
        .filter_map(|path| {
            let id = path.file_stem()?.to_str()?.to_string();
            (!KNOWN.iter().any(|k| k.id == id)).then(|| PackInfo {
                name: id.replace(['_', '-'], " "),
                id,
                path,
                installed: true,
                known: None,
            })
        })
        .collect();
    others.sort_by_key(|a| a.name.to_lowercase());
    out.extend(others);
    out
}

/// The packs the browser can download (stored or not), then any other stored ones.
#[cfg(target_arch = "wasm32")]
pub fn list() -> Vec<PackInfo> {
    let offered = || KNOWN.iter().filter(|k| k.in_browser);
    let mut out: Vec<PackInfo> = offered()
        .map(|k| PackInfo {
            id: k.id.into(),
            name: k.name.into(),
            installed: web::has(k.id),
            path: path_of(k.id),
            known: Some(k),
        })
        .collect();
    let mut others: Vec<PackInfo> = web::ids()
        .into_iter()
        .filter(|id| !offered().any(|k| k.id == id))
        .map(|id| PackInfo {
            name: id.replace(['_', '-'], " "),
            path: path_of(&id),
            id,
            installed: true,
            known: None,
        })
        .collect();
    others.sort_by_key(|a| a.name.to_lowercase());
    out.extend(others);
    out
}

pub fn path_of(id: &str) -> PathBuf {
    packs_dir().join(format!("{id}.sf2"))
}

/// A download in progress.
#[derive(Default)]
pub struct Download {
    pub done: AtomicU64,
    pub total: AtomicU64,
    pub cancel: AtomicBool,
    /// Set when it ends: `Ok` or the reason it failed.
    pub result: Mutex<Option<Result<(), String>>>,
}

impl Download {
    pub fn fraction(&self) -> f32 {
        let t = self.total.load(Ordering::Relaxed);
        if t == 0 {
            0.0
        } else {
            self.done.load(Ordering::Relaxed) as f32 / t as f32
        }
    }
}

/// Download a known pack on a background thread, into a `.part` file that is checked (size,
/// and that it reads as a SoundFont) and then renamed into place.
#[cfg(not(target_arch = "wasm32"))]
pub fn download(pack: &'static KnownPack) -> Arc<Download> {
    let d = Arc::new(Download::default());
    d.total.store(pack.size, Ordering::Relaxed);
    let job = d.clone();
    std::thread::Builder::new()
        .name("numerals-pack-download".into())
        .spawn(move || {
            let r = fetch(pack, &job);
            if r.is_err() {
                let _ = std::fs::remove_file(part_path(pack));
            }
            *job.result.lock() = Some(r);
        })
        .ok();
    d
}

/// Download a known pack into the browser's storage.
#[cfg(target_arch = "wasm32")]
pub fn download(pack: &'static KnownPack) -> Arc<Download> {
    let d = Arc::new(Download::default());
    d.total.store(pack.size, Ordering::Relaxed);
    web::download(pack, d.clone());
    d
}

#[cfg(not(target_arch = "wasm32"))]
fn part_path(pack: &KnownPack) -> PathBuf {
    packs_dir().join(format!("{}.sf2.part", pack.id))
}

#[cfg(not(target_arch = "wasm32"))]
fn fetch(pack: &KnownPack, d: &Download) -> Result<(), String> {
    let dir = packs_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("Can't create {}: {e}", dir.display()))?;
    let agent = numerals_hooktheory::http::agent(None);
    let mut res = agent
        .get(pack.url)
        .call()
        .map_err(|e| format!("Download failed: {e}"))?;
    if res.status() != 200 {
        return Err(format!("The server answered {}.", res.status()));
    }
    let part = part_path(pack);
    let mut file =
        std::fs::File::create(&part).map_err(|e| format!("Can't write {}: {e}", part.display()))?;
    let mut body = res.body_mut().with_config().limit(pack.size + 1).reader();
    let mut buf = vec![0u8; 256 * 1024];
    let mut got = 0u64;
    loop {
        if d.cancel.load(Ordering::Relaxed) {
            return Err("Cancelled.".into());
        }
        let n = body
            .read(&mut buf)
            .map_err(|e| format!("Download failed: {e}"))?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n])
            .map_err(|e| format!("Can't write {}: {e}", part.display()))?;
        got += n as u64;
        d.done.store(got, Ordering::Relaxed);
    }
    file.flush().map_err(|e| e.to_string())?;
    drop(file);
    if got != pack.size {
        return Err(format!(
            "The file is {got} bytes, not the expected {}. Not installed.",
            pack.size
        ));
    }
    let mut f = std::fs::File::open(&part).map_err(|e| e.to_string())?;
    SoundFont::new(&mut f).map_err(|e| format!("The file isn't a SoundFont: {e:?}"))?;
    std::fs::rename(&part, path_of(pack.id)).map_err(|e| e.to_string())
}

/// Delete an installed pack.
#[cfg(target_arch = "wasm32")]
pub fn remove(id: &str) -> std::io::Result<()> {
    web::remove(id);
    Ok(())
}

/// Delete an installed pack.
#[cfg(not(target_arch = "wasm32"))]
pub fn remove(id: &str) -> std::io::Result<()> {
    std::fs::remove_file(path_of(id))
}

/// A preset in a pack.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preset {
    pub bank: u16,
    pub program: u8,
    pub name: String,
}

/// The pack the audio thread plays, and its loading state.
#[derive(Default)]
pub enum PackState {
    #[default]
    Off,
    Loading(String),
    Ready {
        id: String,
        font: Arc<SoundFont>,
        presets: Arc<Vec<Preset>>,
        /// The sample rate its synthesizer was built for.
        rate: u32,
    },
    Failed(String, String),
}

/// Loads packs and hands synthesizers to the audio thread.
#[derive(Default)]
pub struct PackLoader {
    pub state: Arc<Mutex<PackState>>,
}

impl PackLoader {
    /// The id of the pack loaded or loading.
    pub fn current(&self) -> Option<String> {
        match &*self.state.lock() {
            PackState::Loading(id) | PackState::Ready { id, .. } | PackState::Failed(id, _) => {
                Some(id.clone())
            }
            PackState::Off => None,
        }
    }

    pub fn presets(&self) -> Option<Arc<Vec<Preset>>> {
        match &*self.state.lock() {
            PackState::Ready { presets, .. } => Some(presets.clone()),
            _ => None,
        }
    }

    /// Keep the audio thread playing `want` at the host's sample rate: load it, rebuild after a
    /// sample-rate change, or turn the pack off. Cheap when nothing changed; call every frame.
    pub fn sync(&self, shared: &Arc<Shared>, want: Option<&str>) {
        // Drop the synthesizer the audio thread let go of, here and not there.
        if let Some(mut slot) = shared.sound_slot.try_lock() {
            slot.retired.take();
        }
        let rate = shared.sample_rate.load(Ordering::Relaxed);
        let mut st = self.state.lock();
        match (&*st, want) {
            (PackState::Off, None) => {}
            (_, None) => {
                *st = PackState::Off;
                shared.sound_slot.lock().pending = Some(None);
            }
            (PackState::Loading(id), Some(w)) | (PackState::Failed(id, _), Some(w)) if id == w => {}
            (
                PackState::Ready {
                    id, font, rate: r, ..
                },
                Some(w),
            ) if id == w => {
                if *r != rate && rate > 0 {
                    let synth = make_synth(font, rate as f32);
                    shared.sound_slot.lock().pending = Some(synth);
                    if let PackState::Ready { rate: r, .. } = &mut *st {
                        *r = rate;
                    }
                }
            }
            (_, Some(w)) => {
                let id = w.to_string();
                *st = PackState::Loading(id.clone());
                let state = self.state.clone();
                let shared = shared.clone();
                spawn_load(id, state, shared);
            }
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn spawn_load(id: String, state: Arc<Mutex<PackState>>, shared: Arc<Shared>) {
    std::thread::Builder::new()
        .name("numerals-pack-load".into())
        .spawn(move || load(&id, &state, &shared))
        .ok();
}

#[cfg(target_arch = "wasm32")]
fn spawn_load(id: String, state: Arc<Mutex<PackState>>, shared: Arc<Shared>) {
    wasm_bindgen_futures::spawn_local(async move {
        let font = web::read(&id).await;
        finish_load(&id, font, &state, &shared);
    });
}

#[cfg(not(target_arch = "wasm32"))]
fn load(id: &str, state: &Mutex<PackState>, shared: &Shared) {
    let path = path_of(id);
    let font = std::fs::File::open(&path)
        .map_err(|e| e.to_string())
        .and_then(|f| {
            SoundFont::new(&mut std::io::BufReader::new(f)).map_err(|e| format!("{e:?}"))
        });
    finish_load(id, font.map(Arc::new), state, shared);
}

/// Hand a pack that has been read (or why it couldn't be) to the audio thread.
fn finish_load(
    id: &str,
    font: Result<Arc<SoundFont>, String>,
    state: &Mutex<PackState>,
    shared: &Shared,
) {
    let mut st = state.lock();
    // Another pack may have been picked meanwhile.
    if !matches!(&*st, PackState::Loading(l) if l == id) {
        return;
    }
    match font {
        Ok(font) => {
            let mut presets: Vec<Preset> = font
                .get_presets()
                .iter()
                .map(|p| Preset {
                    bank: p.get_bank_number().clamp(0, u16::MAX as i32) as u16,
                    program: p.get_patch_number().clamp(0, 127) as u8,
                    name: p.get_name().trim().to_string(),
                })
                .collect();
            presets.sort_by_key(|p| (p.bank, p.program));
            let rate = shared.sample_rate.load(Ordering::Relaxed).max(1);
            shared.sound_slot.lock().pending = Some(make_synth(&font, rate as f32));
            *st = PackState::Ready {
                id: id.to_string(),
                font,
                presets: Arc::new(presets),
                rate,
            };
        }
        Err(e) => *st = PackState::Failed(id.to_string(), e),
    }
}

/// The General MIDI instrument names, for when no pack is loaded.
pub const GM_NAMES: [&str; 128] = [
    "Acoustic Grand Piano",
    "Bright Acoustic Piano",
    "Electric Grand Piano",
    "Honky-tonk Piano",
    "Electric Piano 1",
    "Electric Piano 2",
    "Harpsichord",
    "Clavinet",
    "Celesta",
    "Glockenspiel",
    "Music Box",
    "Vibraphone",
    "Marimba",
    "Xylophone",
    "Tubular Bells",
    "Dulcimer",
    "Drawbar Organ",
    "Percussive Organ",
    "Rock Organ",
    "Church Organ",
    "Reed Organ",
    "Accordion",
    "Harmonica",
    "Tango Accordion",
    "Acoustic Guitar (nylon)",
    "Acoustic Guitar (steel)",
    "Electric Guitar (jazz)",
    "Electric Guitar (clean)",
    "Electric Guitar (muted)",
    "Overdriven Guitar",
    "Distortion Guitar",
    "Guitar Harmonics",
    "Acoustic Bass",
    "Electric Bass (finger)",
    "Electric Bass (pick)",
    "Fretless Bass",
    "Slap Bass 1",
    "Slap Bass 2",
    "Synth Bass 1",
    "Synth Bass 2",
    "Violin",
    "Viola",
    "Cello",
    "Contrabass",
    "Tremolo Strings",
    "Pizzicato Strings",
    "Orchestral Harp",
    "Timpani",
    "String Ensemble 1",
    "String Ensemble 2",
    "Synth Strings 1",
    "Synth Strings 2",
    "Choir Aahs",
    "Voice Oohs",
    "Synth Voice",
    "Orchestra Hit",
    "Trumpet",
    "Trombone",
    "Tuba",
    "Muted Trumpet",
    "French Horn",
    "Brass Section",
    "Synth Brass 1",
    "Synth Brass 2",
    "Soprano Sax",
    "Alto Sax",
    "Tenor Sax",
    "Baritone Sax",
    "Oboe",
    "English Horn",
    "Bassoon",
    "Clarinet",
    "Piccolo",
    "Flute",
    "Recorder",
    "Pan Flute",
    "Blown Bottle",
    "Shakuhachi",
    "Whistle",
    "Ocarina",
    "Lead 1 (square)",
    "Lead 2 (sawtooth)",
    "Lead 3 (calliope)",
    "Lead 4 (chiff)",
    "Lead 5 (charang)",
    "Lead 6 (voice)",
    "Lead 7 (fifths)",
    "Lead 8 (bass + lead)",
    "Pad 1 (new age)",
    "Pad 2 (warm)",
    "Pad 3 (polysynth)",
    "Pad 4 (choir)",
    "Pad 5 (bowed)",
    "Pad 6 (metallic)",
    "Pad 7 (halo)",
    "Pad 8 (sweep)",
    "FX 1 (rain)",
    "FX 2 (soundtrack)",
    "FX 3 (crystal)",
    "FX 4 (atmosphere)",
    "FX 5 (brightness)",
    "FX 6 (goblins)",
    "FX 7 (echoes)",
    "FX 8 (sci-fi)",
    "Sitar",
    "Banjo",
    "Shamisen",
    "Koto",
    "Kalimba",
    "Bagpipe",
    "Fiddle",
    "Shanai",
    "Tinkle Bell",
    "Agogo",
    "Steel Drums",
    "Woodblock",
    "Taiko Drum",
    "Melodic Tom",
    "Synth Drum",
    "Reverse Cymbal",
    "Guitar Fret Noise",
    "Breath Noise",
    "Seashore",
    "Bird Tweet",
    "Telephone Ring",
    "Helicopter",
    "Applause",
    "Gunshot",
];

/// The General MIDI families, 8 programs each.
pub const GM_FAMILIES: [&str; 16] = [
    "Piano",
    "Chromatic percussion",
    "Organ",
    "Guitar",
    "Bass",
    "Strings",
    "Ensemble",
    "Brass",
    "Reed",
    "Pipe",
    "Synth lead",
    "Synth pad",
    "Synth effects",
    "Ethnic",
    "Percussive",
    "Sound effects",
];
