//! The standalone app: settings saved in the user's config folder, command-line overrides,
//! device lists for the in-app settings menu, and autosave of the open song.
//!
//! Precedence for each audio and MIDI setting: a command-line flag, then the saved setting, then
//! the system default. A saved device that is not connected is skipped, so the app still opens.

use crate::prefs::UiPrefs;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// Saved settings. Every device field is optional; `None` means the system default (audio) or
/// not connected (MIDI).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub output_device: Option<String>,
    pub sample_rate: Option<u32>,
    pub period_size: Option<u32>,
    pub midi_input: Option<String>,
    pub midi_output: Option<String>,
    pub prefs: UiPrefs,
    /// The song file last opened or saved, for the title and the next Save.
    pub last_file: Option<PathBuf>,
    /// Songs opened or saved lately, newest first, for the welcome screen.
    pub recent: Vec<PathBuf>,
}

/// How many recent songs are remembered.
const RECENT_MAX: usize = 10;

/// Held while the settings file is read and written back, which both the UI thread and the
/// autosave thread do.
static SETTINGS_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn settings_lock() -> std::sync::MutexGuard<'static, ()> {
    SETTINGS_LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

/// The folder for settings and the autosaved session.
pub fn config_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("NUMERALS_CONFIG_DIR") {
        return PathBuf::from(dir);
    }
    #[cfg(any(target_os = "android", target_os = "ios"))]
    if let Some(b) = crate::host::bridge::get() {
        return b.files_dir();
    }
    let home = || {
        std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_default()
    };
    if cfg!(target_os = "macos") {
        home().join("Library/Application Support/Numerals")
    } else if cfg!(target_os = "windows") {
        std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(home)
            .join("Numerals")
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home().join(".config"))
            .join("numerals")
    }
}

pub fn settings_path() -> PathBuf {
    config_dir().join("settings.json")
}

pub fn session_path() -> PathBuf {
    config_dir().join("session.numerals")
}

impl Settings {
    pub fn load_from(path: &Path) -> Settings {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    pub fn save_to(&self, path: &Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let text = serde_json::to_string_pretty(self).map_err(std::io::Error::other)?;
        write_atomic(path, text.as_bytes())
    }

    /// Command-line flags for the saved settings, leaving out any the user gave on the command
    /// line and any device that is not connected now.
    pub fn to_args(&self, user_args: &[String], devices: &Devices) -> Vec<String> {
        let given = |flag: &str| {
            user_args
                .iter()
                .any(|a| a == flag || a.starts_with(&format!("{flag}=")))
        };
        let mut out = Vec::new();
        let mut push = |flag: &str, value: String| {
            if !given(flag) {
                out.push(flag.to_string());
                out.push(value);
            }
        };
        if let Some(d) = &self.output_device
            && devices.audio_outputs.contains(d)
        {
            push("--output-device", d.clone());
        }
        if let Some(r) = self.sample_rate {
            push("--sample-rate", r.to_string());
        }
        if let Some(p) = self.period_size {
            push("--period-size", p.to_string());
        }
        if let Some(d) = &self.midi_input
            && devices.midi_inputs.contains(d)
        {
            push("--midi-input", d.clone());
        }
        if let Some(d) = &self.midi_output
            && devices.midi_outputs.contains(d)
        {
            push("--midi-output", d.clone());
        }
        out
    }
}

/// Put `file` at the front of the recent list, once.
fn push_recent(recent: &mut Vec<PathBuf>, file: &Path) {
    recent.retain(|p| p != file);
    recent.insert(0, file.to_path_buf());
    recent.truncate(RECENT_MAX);
}

/// Remember a song that was opened or saved. The browser keeps files only until the page
/// closes, so it remembers none.
pub fn add_recent(file: &Path) {
    if cfg!(target_arch = "wasm32") {
        return;
    }
    #[cfg(all(target_os = "macos", feature = "app-store"))]
    crate::bookmarks::remember(file);
    let _lock = settings_lock();
    let path = settings_path();
    let mut s = Settings::load_from(&path);
    push_recent(&mut s.recent, file);
    let _ = s.save_to(&path);
}

/// The recent songs that are still there, newest first.
pub fn recent_files() -> Vec<PathBuf> {
    if cfg!(target_arch = "wasm32") {
        return Vec::new();
    }
    let mut recent = Settings::load_from(&settings_path()).recent;
    recent.retain(|p| p.is_file());
    recent
}

/// Write through a temporary file, so a crash never leaves half a file.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, path)
}

/// Device names as the audio and MIDI backends report them.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Devices {
    pub audio_outputs: Vec<String>,
    pub midi_inputs: Vec<String>,
    pub midi_outputs: Vec<String>,
}

impl Devices {
    #[cfg(feature = "standalone")]
    pub fn scan() -> Devices {
        use cpal::traits::{DeviceTrait, HostTrait};
        let audio_outputs = cpal::default_host()
            .output_devices()
            .map(|it| {
                it.filter_map(|d| d.description().ok().map(|n| n.name().to_string()))
                    .collect()
            })
            .unwrap_or_default();
        let midi_inputs = midir::MidiInput::new("Numerals device list")
            .map(|m| {
                m.ports()
                    .iter()
                    .filter_map(|p| m.port_name(p).ok())
                    .collect()
            })
            .unwrap_or_default();
        let midi_outputs = midir::MidiOutput::new("Numerals device list")
            .map(|m| {
                m.ports()
                    .iter()
                    .filter_map(|p| m.port_name(p).ok())
                    .collect()
            })
            .unwrap_or_default();
        Devices {
            audio_outputs,
            midi_inputs,
            midi_outputs,
        }
    }

    #[cfg(not(feature = "standalone"))]
    pub fn scan() -> Devices {
        Devices::default()
    }
}

/// What the standalone app knows at startup, for the editor's settings menu.
#[derive(Debug, Clone)]
pub struct Launch {
    /// Settings as loaded from disk.
    pub settings: Settings,
    /// Arguments the user typed, without the program name.
    pub user_args: Vec<String>,
    /// The settings the app is running with: saved settings with command-line flags applied.
    pub effective: Settings,
}

static LAUNCH: OnceLock<Launch> = OnceLock::new();

/// Set when running as the standalone app.
pub fn launch() -> Option<&'static Launch> {
    LAUNCH.get()
}

/// The value given for `flag` on the command line, if any.
fn arg_value(args: &[String], flag: &str) -> Option<String> {
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if a == flag {
            return it.next().cloned();
        }
        if let Some(v) = a.strip_prefix(&format!("{flag}=")) {
            return Some(v.to_string());
        }
    }
    None
}

/// Build the argument list for the standalone wrapper, and remember the launch for the editor.
pub fn prepare(program: String, user_args: Vec<String>, devices: &Devices) -> Vec<String> {
    let settings = Settings::load_from(&settings_path());
    let mut args = vec![program];
    args.extend(settings.to_args(&user_args, devices));
    args.extend(user_args.iter().cloned());

    let mut effective = settings.clone();
    let over = |flag: &str, slot: &mut Option<String>| {
        if let Some(v) = arg_value(&user_args, flag) {
            *slot = Some(v);
        }
    };
    over("--output-device", &mut effective.output_device);
    over("--midi-input", &mut effective.midi_input);
    over("--midi-output", &mut effective.midi_output);
    if let Some(v) = arg_value(&user_args, "--sample-rate").and_then(|v| v.parse::<f32>().ok()) {
        effective.sample_rate = Some(v as u32);
    }
    if let Some(v) = arg_value(&user_args, "--period-size").and_then(|v| v.parse().ok()) {
        effective.period_size = Some(v);
    }
    let _ = LAUNCH.set(Launch {
        settings,
        user_args,
        effective,
    });
    args
}

/// Start the app again with the saved settings, dropping command-line flags the settings menu
/// just replaced, then end this process.
pub fn relaunch(replaced: &[&str]) -> std::io::Result<()> {
    let user = launch().map(|l| l.user_args.clone()).unwrap_or_default();
    let mut keep = Vec::new();
    let mut it = user.into_iter();
    while let Some(a) = it.next() {
        if replaced.contains(&a.as_str()) {
            it.next();
            continue;
        }
        if replaced.iter().any(|f| a.starts_with(&format!("{f}="))) {
            continue;
        }
        keep.push(a);
    }
    let exe = std::env::current_exe()?;
    // A sandboxed app cannot run its own executable: ask the system for a new instance.
    let mut cmd = match exe.ancestors().nth(3) {
        Some(bundle) if cfg!(feature = "app-store") => {
            let mut open = std::process::Command::new("/usr/bin/open");
            open.arg("-n").arg(bundle).arg("--args");
            open
        }
        _ => std::process::Command::new(&exe),
    };
    cmd.args(keep).spawn()?;
    std::process::exit(0);
}

#[cfg(not(target_arch = "wasm32"))]
fn read_session() -> Option<String> {
    std::fs::read_to_string(session_path()).ok()
}

#[cfg(target_arch = "wasm32")]
fn read_session() -> Option<String> {
    web_store::get(SESSION_KEY)
}

/// The browser keeps the settings and the autosaved song in its local storage, under these
/// keys, in place of files.
#[cfg(target_arch = "wasm32")]
const SETTINGS_KEY: &str = "numerals.settings";
#[cfg(target_arch = "wasm32")]
const SESSION_KEY: &str = "numerals.session";

#[cfg(target_arch = "wasm32")]
mod web_store {
    fn storage() -> Option<web_sys::Storage> {
        web_sys::window()?.local_storage().ok()?
    }

    pub fn get(key: &str) -> Option<String> {
        storage()?.get_item(key).ok()?
    }

    pub fn set(key: &str, value: &str) {
        if let Some(s) = storage() {
            let _ = s.set_item(key, value);
        }
    }
}

/// Load the autosaved song and the saved layout into a fresh standalone instance.
pub fn restore_session(shared: &crate::shared::Shared) {
    if let Some(l) = launch() {
        shared.prefs.set(l.settings.prefs.clone());
    }
    #[cfg(target_arch = "wasm32")]
    shared.prefs.set(saved_prefs());
    let song = read_session().and_then(|t| numerals_model::from_json(&t).ok());
    let mut song = song.unwrap_or_default();
    // There is no host to link to.
    song.linked = false;
    shared.store.replace(song);
}

/// Save the open song for the next launch.
pub fn save_session(song: &numerals_model::Song) -> std::io::Result<()> {
    std::fs::create_dir_all(config_dir())?;
    write_atomic(&session_path(), numerals_model::to_json(song).as_bytes())
}

/// Save the layout preferences and last file into the settings file, keeping device choices
/// as saved.
pub fn save_prefs(prefs: &UiPrefs, last_file: Option<&Path>) -> std::io::Result<()> {
    let _lock = settings_lock();
    let path = settings_path();
    let mut s = Settings::load_from(&path);
    s.prefs = prefs.clone();
    s.last_file = last_file.map(Path::to_path_buf);
    s.save_to(&path)
}

/// Save only the layout preferences, leaving the rest of the settings file (the standalone
/// app's devices and last file) as it is. The plugin uses this.
pub fn save_prefs_only(prefs: &UiPrefs) -> std::io::Result<()> {
    let _lock = settings_lock();
    let path = settings_path();
    let mut s = Settings::load_from(&path);
    if s.prefs == *prefs {
        return Ok(());
    }
    s.prefs = prefs.clone();
    s.save_to(&path)
}

/// The preferences saved in the settings file, which the standalone app and the plugin share.
/// A new plugin instance starts from these; a project that saved its own keeps them.
pub fn saved_prefs() -> UiPrefs {
    #[cfg(target_arch = "wasm32")]
    return web_store::get(SETTINGS_KEY)
        .and_then(|t| serde_json::from_str::<Settings>(&t).ok())
        .unwrap_or_default()
        .prefs;
    #[cfg(not(target_arch = "wasm32"))]
    Settings::load_from(&settings_path()).prefs
}

enum SaveJob {
    Session(String),
    Prefs(
        Box<UiPrefs>,
        #[cfg_attr(target_arch = "wasm32", allow(dead_code))] Option<PathBuf>,
    ),
    /// Preferences from the plugin, which has no last file to keep.
    PluginPrefs(Box<UiPrefs>),
}

/// Queue a save on a background thread, which writes the latest of each kind a moment later.
/// Saves never wait on the window's next frame, so nothing is lost if the app is killed.
#[cfg(target_arch = "wasm32")]
fn queue(job: SaveJob) {
    // No threads in the browser, and local storage is quick: save at once.
    match job {
        SaveJob::Session(s) => web_store::set(SESSION_KEY, &s),
        SaveJob::Prefs(p, _) | SaveJob::PluginPrefs(p) => {
            let settings = Settings {
                prefs: *p,
                ..Default::default()
            };
            if let Ok(text) = serde_json::to_string(&settings) {
                web_store::set(SETTINGS_KEY, &text);
            }
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn queue(job: SaveJob) {
    use std::sync::Mutex;
    use std::sync::mpsc::{Sender, channel};
    static TX: OnceLock<Mutex<Sender<SaveJob>>> = OnceLock::new();
    let tx = TX.get_or_init(|| {
        let (tx, rx) = channel::<SaveJob>();
        std::thread::Builder::new()
            .name("numerals-autosave".into())
            .spawn(move || {
                while let Ok(first) = rx.recv() {
                    let (mut session, mut prefs, mut plugin_prefs) = (None, None, None);
                    let mut take = |j: SaveJob| match j {
                        SaveJob::Session(s) => session = Some(s),
                        SaveJob::Prefs(p, f) => prefs = Some((p, f)),
                        SaveJob::PluginPrefs(p) => plugin_prefs = Some(p),
                    };
                    take(first);
                    while let Ok(j) = rx.recv_timeout(std::time::Duration::from_millis(300)) {
                        take(j);
                    }
                    if let Some(s) = session {
                        let _ = std::fs::create_dir_all(config_dir())
                            .and_then(|_| write_atomic(&session_path(), s.as_bytes()));
                    }
                    if let Some((p, f)) = prefs {
                        let _ = save_prefs(&p, f.as_deref());
                    }
                    if let Some(p) = plugin_prefs {
                        let _ = save_prefs_only(&p);
                    }
                }
            })
            .expect("start the autosave thread");
        Mutex::new(tx)
    });
    if let Ok(tx) = tx.lock() {
        let _ = tx.send(job);
    }
}

/// Save the song for the next launch, in the background.
pub fn queue_session(song: &numerals_model::Song) {
    queue(SaveJob::Session(numerals_model::to_json(song)));
}

/// Save the layout and last file, in the background.
pub fn queue_prefs(prefs: &UiPrefs, last_file: Option<&Path>) {
    queue(SaveJob::Prefs(
        Box::new(prefs.clone()),
        last_file.map(Path::to_path_buf),
    ));
}

/// Save the layout preferences from the plugin, in the background.
pub fn queue_plugin_prefs(prefs: &UiPrefs) {
    queue(SaveJob::PluginPrefs(Box::new(prefs.clone())));
}

/// Run the standalone app. Returns false if the audio backend or window failed.
#[cfg(feature = "standalone")]
pub fn run() -> bool {
    #[cfg(all(target_os = "macos", feature = "app-store"))]
    crate::bookmarks::restore();
    let mut argv = std::env::args();
    let program = argv.next().unwrap_or_else(|| "numerals".into());
    let user: Vec<String> = argv.collect();
    let devices = Devices::scan();
    let args = prepare(program, user, &devices);
    nice_plug::prelude::nice_export_standalone_with_args::<crate::Numerals, _>(args)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn devices() -> Devices {
        Devices {
            audio_outputs: vec!["Speakers".into()],
            midi_inputs: vec!["Keys".into()],
            midi_outputs: vec!["Synth".into()],
        }
    }

    #[test]
    fn command_line_wins_and_missing_devices_are_skipped() {
        let s = Settings {
            output_device: Some("Speakers".into()),
            sample_rate: Some(44100),
            midi_input: Some("Unplugged".into()),
            midi_output: Some("Synth".into()),
            ..Default::default()
        };
        let user = vec![
            "--midi-output=Other".to_string(),
            "--tempo".into(),
            "90".into(),
        ];
        let args = s.to_args(&user, &devices());
        assert_eq!(
            args,
            ["--output-device", "Speakers", "--sample-rate", "44100"]
        );
    }

    #[test]
    fn settings_round_trip_and_tolerate_junk() {
        let dir = std::env::temp_dir().join(format!("numerals-test-{}", std::process::id()));
        let path = dir.join("settings.json");
        let s = Settings {
            midi_input: Some("Keys".into()),
            prefs: UiPrefs {
                zoom: 1.5,
                ..Default::default()
            },
            ..Default::default()
        };
        s.save_to(&path).unwrap();
        assert_eq!(Settings::load_from(&path), s);
        std::fs::write(&path, "{ not json").unwrap();
        assert_eq!(Settings::load_from(&path), Settings::default());
        std::fs::write(&path, r#"{"midi_input":"X","unknown":1}"#).unwrap();
        assert_eq!(Settings::load_from(&path).midi_input.as_deref(), Some("X"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn recent_files_are_newest_first_and_capped() {
        let mut recent = Vec::new();
        for i in 0..RECENT_MAX + 3 {
            push_recent(&mut recent, Path::new(&format!("{i}.numerals")));
        }
        assert_eq!(recent.len(), RECENT_MAX);
        push_recent(&mut recent, Path::new("5.numerals"));
        assert_eq!(recent[0], Path::new("5.numerals"));
        assert_eq!(recent.iter().filter(|p| **p == recent[0]).count(), 1);
    }

    #[test]
    fn arg_values() {
        let a: Vec<String> = ["--midi-input", "A B", "--x=1"].map(String::from).into();
        assert_eq!(arg_value(&a, "--midi-input").as_deref(), Some("A B"));
        assert_eq!(arg_value(&a, "--x").as_deref(), Some("1"));
        assert_eq!(arg_value(&a, "--y"), None);
    }
}
