//! Update check: ask GitHub for the latest release and compare it with this build's version.
//!
//! The check runs on a background thread. The editor polls [`Checker::state`] each frame, and the
//! Updates pane opens the release's installer (or its page) in the browser.

use parking_lot::Mutex;
use serde::Deserialize;
use std::sync::Arc;
#[cfg(not(target_arch = "wasm32"))]
use std::time::Duration;

/// This build's version, such as `0.2.0-beta.2+sha.1a2b3c4`.
pub const CURRENT: &str = env!("CARGO_PKG_VERSION");

/// Whether an app store delivers this build's updates. Stores do not allow an app to point
/// elsewhere for them.
pub const FROM_STORE: bool = cfg!(any(target_os = "ios", feature = "app-store"));

/// The version without the commit: a release's is its tag's.
pub fn release_version() -> &'static str {
    CURRENT.split('+').next().unwrap_or(CURRENT)
}

/// Whether this build came from a release tag. Local (`-dev`) and main (`-preview`) builds have
/// no release to compare with or show notes for.
pub fn is_release() -> bool {
    is_release_version(release_version())
}

fn is_release_version(v: &str) -> bool {
    !matches!(v.split_once('-'), Some((_, "dev" | "preview")))
}

#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
const LATEST_URL: &str = "https://api.github.com/repos/nikkomiu/numerals/releases/latest";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    /// The version without the leading `v`.
    pub version: String,
    /// The release page.
    pub page: String,
    /// The installer for this platform, if the release has one. Falls back to the page.
    pub download: Option<String>,
    /// Release notes (markdown), possibly empty.
    pub notes: String,
}

impl Release {
    /// Where the Download button goes.
    pub fn link(&self) -> &str {
        self.download.as_deref().unwrap_or(&self.page)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum State {
    #[default]
    Idle,
    Checking,
    UpToDate(Release),
    Available(Release),
    Failed(String),
}

/// A check in flight or finished. Cheap to clone; shared with the worker thread.
#[derive(Default)]
pub struct Checker {
    state: Arc<Mutex<State>>,
}

impl Checker {
    pub fn state(&self) -> State {
        self.state.lock().clone()
    }

    pub fn is_checking(&self) -> bool {
        matches!(*self.state.lock(), State::Checking)
    }

    /// Start a check unless one is running.
    pub fn start(&self) {
        if !is_release() {
            *self.state.lock() =
                State::Failed("Development and preview builds don't check for updates.".into());
            return;
        }
        {
            let mut s = self.state.lock();
            if matches!(*s, State::Checking) {
                return;
            }
            *s = State::Checking;
        }
        let slot = self.state.clone();
        let spawned = std::thread::Builder::new()
            .name("numerals-update-check".into())
            .spawn({
                let slot = slot.clone();
                move || {
                    let r = fetch_latest().map(|rel| {
                        if is_newer(&rel.version, CURRENT) {
                            State::Available(rel)
                        } else {
                            State::UpToDate(rel)
                        }
                    });
                    *slot.lock() = r.unwrap_or_else(State::Failed);
                }
            });
        if spawned.is_err() {
            *slot.lock() = State::Failed("Couldn't start the update check.".into());
        }
    }
}

#[derive(Deserialize)]
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
struct ApiRelease {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<ApiAsset>,
}

#[derive(Deserialize)]
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
struct ApiAsset {
    name: String,
    browser_download_url: String,
}

/// The browser always loads the newest version, so there is nothing to check.
#[cfg(target_arch = "wasm32")]
fn fetch_latest() -> Result<Release, String> {
    Err("The browser always runs the newest version.".into())
}

#[cfg(not(target_arch = "wasm32"))]
fn fetch_latest() -> Result<Release, String> {
    let agent = numerals_hooktheory::http::agent(Some(Duration::from_secs(15)));
    let mut res = agent
        .get(LATEST_URL)
        .header("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| format!("Couldn't reach GitHub: {e}"))?;
    match res.status().as_u16() {
        200 => {}
        404 => return Err("No release has been published yet.".into()),
        403 | 429 => return Err("GitHub is limiting requests right now. Try again later.".into()),
        s => return Err(format!("GitHub answered {s}.")),
    }
    let body = res
        .body_mut()
        .with_config()
        .limit(2 * 1024 * 1024)
        .read_to_string()
        .map_err(|e| format!("Couldn't read GitHub's answer: {e}"))?;
    parse_release(&body)
}

#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
fn parse_release(json: &str) -> Result<Release, String> {
    let r: ApiRelease =
        serde_json::from_str(json).map_err(|e| format!("Unexpected answer from GitHub: {e}"))?;
    let version = r.tag_name.trim().trim_start_matches(['v', 'V']).to_string();
    if parse_version(&version).is_none() {
        return Err(format!(
            "Can't read the release version \"{}\".",
            r.tag_name
        ));
    }
    let _ = r.prerelease; // /releases/latest never returns one.
    let download = pick_asset(&r.assets).map(|a| a.browser_download_url.clone());
    Ok(Release {
        version,
        page: r.html_url,
        download,
        notes: r.body.unwrap_or_default(),
    })
}

/// The installer for this platform, by the names the release workflow gives them.
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
fn pick_asset(assets: &[ApiAsset]) -> Option<&ApiAsset> {
    let wants: &[&str] = if cfg!(target_os = "android") {
        &[".apk"]
    } else if cfg!(target_os = "macos") {
        &[".dmg", "macos-universal.zip"]
    } else if cfg!(target_os = "windows") {
        &["-setup.exe", "windows-x86_64.zip"]
    } else {
        &[".AppImage", ".deb", "linux-x86_64.zip"]
    };
    wants
        .iter()
        .find_map(|w| assets.iter().find(|a| a.name.ends_with(w)))
}

/// `major.minor.patch` and an optional `-suffix`; the suffix marks a pre-release.
fn parse_version(v: &str) -> Option<([u64; 3], bool)> {
    let v = v.split('+').next()?;
    let (core, pre) = match v.split_once('-') {
        Some((c, _)) => (c, true),
        None => (v, false),
    };
    let mut parts = core.split('.');
    let mut n = [0u64; 3];
    for slot in &mut n {
        *slot = parts.next()?.parse().ok()?;
    }
    parts.next().is_none().then_some((n, pre))
}

/// Whether `latest` is a later version than `current`. A pre-release sorts before its release.
pub fn is_newer(latest: &str, current: &str) -> bool {
    match (parse_version(latest), parse_version(current)) {
        (Some((a, a_pre)), Some((b, b_pre))) => (a, !a_pre) > (b, !b_pre),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_release_builds() {
        assert!(is_release_version("0.2.0"));
        assert!(is_release_version("0.2.0-beta.2"));
        assert!(!is_release_version("0.0.1-dev"));
        assert!(!is_release_version("0.2.0-preview"));
    }

    #[test]
    fn compares_versions() {
        assert!(is_newer("0.1.2", "0.1.1"));
        assert!(is_newer("0.2.0", "0.1.9"));
        assert!(is_newer("1.0.0", "0.99.99"));
        assert!(!is_newer("0.1.1", "0.1.1"));
        assert!(!is_newer("0.1.0", "0.1.1"));
        assert!(is_newer("0.2.0", "0.2.0-beta.1"));
        assert!(!is_newer("0.2.0-beta.1", "0.2.0"));
        assert!(!is_newer("junk", "0.1.1"));
    }

    #[test]
    fn parses_a_release() {
        let json = r#"{
            "tag_name": "v0.2.0",
            "html_url": "https://github.com/nikkomiu/numerals/releases/tag/v0.2.0",
            "body": "Notes",
            "assets": [
                {"name": "Numerals-0.2.0-android-arm64.apk", "browser_download_url": "https://x/a.apk"},
                {"name": "Numerals-0.2.0.dmg", "browser_download_url": "https://x/a.dmg"},
                {"name": "Numerals-0.2.0-setup.exe", "browser_download_url": "https://x/a.exe"},
                {"name": "Numerals-0.2.0-x86_64.AppImage", "browser_download_url": "https://x/a.AppImage"}
            ]
        }"#;
        let r = parse_release(json).unwrap();
        assert_eq!(r.version, "0.2.0");
        assert_eq!(r.notes, "Notes");
        assert!(r.download.is_some());
        assert!(parse_release(r#"{"tag_name":"nightly","html_url":"u"}"#).is_err());
    }

    #[test]
    fn falls_back_to_the_release_page() {
        let r = parse_release(r#"{"tag_name":"v0.2.0","html_url":"https://page"}"#).unwrap();
        assert_eq!(r.link(), "https://page");
    }
}
