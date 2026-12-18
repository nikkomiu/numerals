//! The Hooktheory Trends API: sign in, next-chord probabilities, and songs that use a
//! progression. Requests are rate limited client-side to the documented 10 per 10 seconds.

use numerals_theory::Mode;
use serde::Deserialize;
use std::collections::VecDeque;
use std::time::Duration;
use thiserror::Error;
use web_time::Instant;

pub const BASE_URL: &str = "https://api.hooktheory.com/v1/";
const RATE_LIMIT: usize = 10;
const RATE_WINDOW: Duration = Duration::from_secs(10);
/// Longest we wait on a 429 before giving up.
const MAX_RETRY_WAIT: Duration = Duration::from_secs(30);

/// A raw HTTP response.
#[derive(Debug, Clone)]
pub struct HttpResponse {
    pub status: u16,
    pub body: String,
    /// `Retry-After` in seconds, on a 429.
    pub retry_after: Option<u64>,
}

/// The HTTP layer, swappable for tests.
pub trait Transport: Send + 'static {
    fn get(&mut self, url: &str, bearer: &str) -> Result<HttpResponse, ApiError>;
    fn post_json(&mut self, url: &str, body: &str) -> Result<HttpResponse, ApiError>;
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ApiError {
    #[error("sign in to Hooktheory first")]
    NotSignedIn,
    #[error("Hooktheory rejected the username or password")]
    BadCredentials,
    #[error("the Hooktheory session expired; sign in again")]
    Expired,
    #[error("Hooktheory is rate limiting requests; try again in {0} s")]
    RateLimited(u64),
    #[error("Hooktheory returned HTTP {0}")]
    Http(u16),
    #[error("network error: {0}")]
    Network(String),
    #[error("unexpected response from Hooktheory: {0}")]
    Parse(String),
}

/// One possible next chord.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Node {
    #[serde(rename = "chord_ID", deserialize_with = "string_or_number")]
    pub chord_id: String,
    #[serde(rename = "chord_HTML", default)]
    pub chord_html: String,
    #[serde(default)]
    pub probability: f64,
    #[serde(deserialize_with = "string_or_number")]
    pub child_path: String,
}

/// A song section that contains a progression.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct SongRef {
    #[serde(default)]
    pub artist: String,
    #[serde(default)]
    pub song: String,
    #[serde(default)]
    pub section: String,
    #[serde(default)]
    pub url: String,
}

#[derive(Deserialize)]
struct AuthReply {
    #[serde(default)]
    username: String,
    activkey: String,
}

fn string_or_number<'de, D: serde::Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    match serde_json::Value::deserialize(d)? {
        serde_json::Value::String(s) => Ok(s),
        serde_json::Value::Number(n) => Ok(n.to_string()),
        other => Err(serde::de::Error::custom(format!(
            "expected string, got {other}"
        ))),
    }
}

/// An API session. The token lives only in memory and is dropped with the session.
pub struct Api<T: Transport> {
    transport: T,
    token: Option<String>,
    username: Option<String>,
    /// The username and password to sign in again with when the token is rejected. Kept only
    /// when the user asked to be remembered, and only in memory.
    renew: Option<(String, String)>,
    recent: VecDeque<Instant>,
    sleep: fn(Duration),
}

impl<T: Transport> Api<T> {
    pub fn new(transport: T) -> Self {
        Api {
            transport,
            token: None,
            username: None,
            renew: None,
            recent: VecDeque::new(),
            sleep: std::thread::sleep,
        }
    }

    /// Replace the sleep function (tests use a no-op).
    pub fn with_sleep(mut self, sleep: fn(Duration)) -> Self {
        self.sleep = sleep;
        self
    }

    pub fn is_signed_in(&self) -> bool {
        self.token.is_some()
    }

    pub fn username(&self) -> Option<&str> {
        self.username.as_deref()
    }

    pub fn sign_out(&mut self) {
        self.token = None;
        self.username = None;
        self.renew = None;
    }

    /// Keep the username and password (in memory) to sign in again whenever the short-lived
    /// token is rejected, or stop keeping them.
    pub fn keep_credentials(&mut self, creds: Option<(String, String)>) {
        self.renew = creds;
    }

    /// Whether a rejected token will be renewed by signing in again.
    pub fn renews(&self) -> bool {
        self.renew.is_some()
    }

    fn throttle(&mut self) {
        let now = Instant::now();
        while let Some(&t) = self.recent.front() {
            if now.duration_since(t) >= RATE_WINDOW {
                self.recent.pop_front();
            } else {
                break;
            }
        }
        if self.recent.len() >= RATE_LIMIT
            && let Some(&oldest) = self.recent.front()
        {
            let wait = RATE_WINDOW.saturating_sub(now.duration_since(oldest));
            (self.sleep)(wait);
            self.recent.pop_front();
        }
        self.recent.push_back(Instant::now());
    }

    /// Sign in with a hooktheory.com username and password. The password is not kept unless
    /// [`Api::keep_credentials`] says so.
    pub fn sign_in(&mut self, username: &str, password: &str) -> Result<String, ApiError> {
        self.throttle();
        let body = serde_json::json!({ "username": username, "password": password }).to_string();
        let r = self
            .transport
            .post_json(&format!("{BASE_URL}users/auth"), &body)?;
        match r.status {
            200..=299 => {}
            401 | 403 | 422 => return Err(ApiError::BadCredentials),
            429 => return Err(ApiError::RateLimited(r.retry_after.unwrap_or(10))),
            s => return Err(ApiError::Http(s)),
        }
        let reply: AuthReply =
            serde_json::from_str(&r.body).map_err(|e| ApiError::Parse(e.to_string()))?;
        if reply.activkey.is_empty() {
            return Err(ApiError::BadCredentials);
        }
        let name = if reply.username.is_empty() {
            username.to_string()
        } else {
            reply.username
        };
        self.token = Some(reply.activkey);
        self.username = Some(name.clone());
        Ok(name)
    }

    fn get_json<R: for<'de> Deserialize<'de>>(&mut self, url: &str) -> Result<R, ApiError> {
        let mut token = self.token.clone().ok_or(ApiError::NotSignedIn)?;
        let mut retried = false;
        let mut renewed = false;
        loop {
            self.throttle();
            let r = self.transport.get(url, &token)?;
            match r.status {
                200..=299 => {
                    return serde_json::from_str(&r.body)
                        .map_err(|e| ApiError::Parse(e.to_string()));
                }
                401 => {
                    // The token is short-lived. With the credentials kept, sign in again once
                    // and retry; without them the session is over.
                    match self.renew.clone() {
                        Some((user, pass)) if !renewed => {
                            renewed = true;
                            if let Err(e) = self.sign_in(&user, &pass) {
                                self.token = None;
                                self.username = None;
                                if e == ApiError::BadCredentials {
                                    self.renew = None;
                                }
                                return Err(e);
                            }
                            token = self.token.clone().ok_or(ApiError::NotSignedIn)?;
                            continue;
                        }
                        _ => {
                            self.token = None;
                            self.username = None;
                            return Err(ApiError::Expired);
                        }
                    }
                }
                429 => {
                    let wait = Duration::from_secs(r.retry_after.unwrap_or(10));
                    if retried || wait > MAX_RETRY_WAIT {
                        return Err(ApiError::RateLimited(wait.as_secs()));
                    }
                    (self.sleep)(wait);
                    retried = true;
                }
                s => return Err(ApiError::Http(s)),
            }
        }
    }

    /// Next-chord probabilities after `path` (a comma-separated chord path, or `None` for the
    /// first chord), in `mode`.
    pub fn nodes(&mut self, path: Option<&str>, mode: Mode) -> Result<Vec<Node>, ApiError> {
        let mut url = format!("{BASE_URL}trends/nodes?scale={}", mode.api_name());
        if let Some(p) = path.filter(|p| !p.is_empty()) {
            url.push_str("&cp=");
            url.push_str(&encode(p));
        }
        let mut nodes: Vec<Node> = self.get_json(&url)?;
        nodes.sort_by(|a, b| {
            b.probability
                .partial_cmp(&a.probability)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        Ok(nodes)
    }

    /// Songs containing `path`, 20 per page, page 1 first. `mode` limits to one scale.
    pub fn songs(
        &mut self,
        path: &str,
        page: u32,
        mode: Option<Mode>,
    ) -> Result<Vec<SongRef>, ApiError> {
        let mut url = format!(
            "{BASE_URL}trends/songs?cp={}&page={}",
            encode(path),
            page.max(1)
        );
        if let Some(m) = mode {
            url.push_str("&scale=");
            url.push_str(m.api_name());
        }
        self.get_json(&url)
    }
}

/// Percent-encode the few characters a chord path can contain.
fn encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            'A'..='Z' | 'a'..='z' | '0'..='9' | '-' | '_' | '.' | '~' | ',' => out.push(c),
            _ => {
                let mut buf = [0u8; 4];
                for b in c.encode_utf8(&mut buf).bytes() {
                    out.push_str(&format!("%{b:02X}"));
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    #[derive(Clone, Default)]
    struct Fake {
        log: Arc<Mutex<Vec<String>>>,
        replies: Arc<Mutex<VecDeque<HttpResponse>>>,
    }

    impl Fake {
        fn reply(&self, status: u16, body: &str) {
            self.replies.lock().unwrap().push_back(HttpResponse {
                status,
                body: body.into(),
                retry_after: Some(1),
            });
        }
    }

    impl Transport for Fake {
        fn get(&mut self, url: &str, bearer: &str) -> Result<HttpResponse, ApiError> {
            self.log
                .lock()
                .unwrap()
                .push(format!("GET {url} [{bearer}]"));
            Ok(self
                .replies
                .lock()
                .unwrap()
                .pop_front()
                .expect("reply queued"))
        }
        fn post_json(&mut self, url: &str, body: &str) -> Result<HttpResponse, ApiError> {
            self.log.lock().unwrap().push(format!("POST {url} {body}"));
            Ok(self
                .replies
                .lock()
                .unwrap()
                .pop_front()
                .expect("reply queued"))
        }
    }

    fn api() -> (Api<Fake>, Fake) {
        let f = Fake::default();
        (Api::new(f.clone()).with_sleep(|_| {}), f)
    }

    #[test]
    fn needs_sign_in() {
        let (mut a, _) = api();
        assert_eq!(a.nodes(None, Mode::Major), Err(ApiError::NotSignedIn));
    }

    #[test]
    fn sign_in_then_nodes_and_songs() {
        let (mut a, f) = api();
        f.reply(200, r#"{"id":1,"username":"someone","activkey":"tok"}"#);
        assert_eq!(a.sign_in("someone", "pw").unwrap(), "someone");
        f.reply(
            200,
            r#"[{"chord_ID":"5","chord_HTML":"V","probability":0.1,"child_path":"1,5"},
                {"chord_ID":"4","chord_HTML":"IV","probability":0.2,"child_path":"1,4"}]"#,
        );
        let nodes = a.nodes(Some("1"), Mode::Dorian).unwrap();
        assert_eq!(nodes[0].chord_id, "4");
        f.reply(
            200,
            r#"[{"artist":"A","song":"S","section":"Chorus","url":"https://example.invalid/x"}]"#,
        );
        let songs = a.songs("1,4", 2, None).unwrap();
        assert_eq!(songs[0].section, "Chorus");
        let log = f.log.lock().unwrap();
        assert!(log[0].starts_with("POST https://api.hooktheory.com/v1/users/auth"));
        assert_eq!(
            log[1],
            "GET https://api.hooktheory.com/v1/trends/nodes?scale=dorian&cp=1 [tok]"
        );
        assert_eq!(
            log[2],
            "GET https://api.hooktheory.com/v1/trends/songs?cp=1,4&page=2 [tok]"
        );
    }

    #[test]
    fn bad_credentials_and_expiry() {
        let (mut a, f) = api();
        f.reply(401, "{}");
        assert_eq!(a.sign_in("x", "y"), Err(ApiError::BadCredentials));
        f.reply(200, r#"{"activkey":"tok"}"#);
        a.sign_in("x", "y").unwrap();
        f.reply(401, "{}");
        assert_eq!(a.nodes(None, Mode::Major), Err(ApiError::Expired));
        assert!(!a.is_signed_in());
    }

    #[test]
    fn renews_a_rejected_token_with_kept_credentials() {
        let (mut a, f) = api();
        f.reply(200, r#"{"username":"someone","activkey":"old"}"#);
        a.sign_in("someone", "pw").unwrap();
        a.keep_credentials(Some(("someone".into(), "pw".into())));
        // Rejected, signs in again, then the retry succeeds.
        f.reply(401, "{}");
        f.reply(200, r#"{"username":"someone","activkey":"new"}"#);
        f.reply(200, "[]");
        assert_eq!(a.nodes(None, Mode::Major), Ok(vec![]));
        assert!(a.is_signed_in());
        // Renewal is tried once per request.
        f.reply(401, "{}");
        f.reply(200, r#"{"username":"someone","activkey":"newer"}"#);
        f.reply(401, "{}");
        assert_eq!(a.nodes(None, Mode::Major), Err(ApiError::Expired));
        // A changed password ends the session and stops renewing.
        a.keep_credentials(Some(("someone".into(), "pw".into())));
        f.reply(200, r#"{"username":"someone","activkey":"t"}"#);
        a.sign_in("someone", "pw").unwrap();
        f.reply(401, "{}");
        f.reply(401, "{}");
        assert_eq!(a.nodes(None, Mode::Major), Err(ApiError::BadCredentials));
        assert!(!a.renews());
    }

    #[test]
    fn retries_once_on_429() {
        let (mut a, f) = api();
        f.reply(200, r#"{"activkey":"tok"}"#);
        a.sign_in("x", "y").unwrap();
        f.reply(429, "");
        f.reply(200, "[]");
        assert_eq!(a.nodes(None, Mode::Major).unwrap(), vec![]);
        f.reply(429, "");
        f.reply(429, "");
        assert_eq!(a.nodes(None, Mode::Major), Err(ApiError::RateLimited(1)));
    }

    #[test]
    fn throttles_to_ten_per_window() {
        static SLEPT: Mutex<Vec<Duration>> = Mutex::new(Vec::new());
        let f = Fake::default();
        let mut a = Api::new(f.clone()).with_sleep(|d| SLEPT.lock().unwrap().push(d));
        f.reply(200, r#"{"activkey":"tok"}"#);
        a.sign_in("x", "y").unwrap();
        for _ in 0..10 {
            f.reply(200, "[]");
            a.nodes(None, Mode::Major).unwrap();
        }
        assert_eq!(SLEPT.lock().unwrap().len(), 1);
    }

    #[test]
    fn encodes_paths() {
        assert_eq!(encode("1,b7,5/6"), "1,b7,5%2F6");
    }
}
