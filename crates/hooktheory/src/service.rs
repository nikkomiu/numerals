//! A background worker that owns the API session, so network calls never block the editor.
//! The editor sends [`Request`]s and polls for [`Reply`]s each frame.

use crate::api::{Api, ApiError, Node, SongRef, Transport};
use crate::credentials::{CredentialStore, SystemStore};
#[cfg(not(target_arch = "wasm32"))]
use crate::http::UreqTransport;
use numerals_theory::Mode;
use std::fmt;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;

pub enum Request {
    /// Sign in; with `remember`, also keep the credentials in the secure store (and in memory,
    /// to renew the token).
    SignIn {
        username: String,
        password: String,
        remember: bool,
    },
    /// Sign in with the credentials in the secure store, if there are any.
    SignInSaved,
    /// Sign out and forget any saved credentials.
    SignOut,
    /// Next chords after `path` (`None` for the first chord).
    Nodes { path: Option<String>, mode: Mode },
    Songs {
        path: String,
        page: u32,
        mode: Option<Mode>,
    },
}

impl fmt::Debug for Request {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            // Never print the password.
            Request::SignIn {
                username, remember, ..
            } => write!(
                f,
                "SignIn {{ username: {username:?}, password: <redacted>, remember: {remember} }}"
            ),
            Request::SignInSaved => write!(f, "SignInSaved"),
            Request::SignOut => write!(f, "SignOut"),
            Request::Nodes { path, mode } => {
                write!(f, "Nodes {{ path: {path:?}, mode: {mode:?} }}")
            }
            Request::Songs { path, page, mode } => {
                write!(
                    f,
                    "Songs {{ path: {path:?}, page: {page}, mode: {mode:?} }}"
                )
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Reply {
    SignedIn {
        username: String,
        /// The credentials are saved and the session renews itself.
        remembered: bool,
    },
    /// [`Request::SignInSaved`] found nothing saved.
    NothingSaved,
    SignedOut,
    /// The secure store failed (the sign-in itself may still have worked).
    StoreFailed(String),
    Nodes {
        path: Option<String>,
        nodes: Vec<Node>,
    },
    Songs {
        path: String,
        page: u32,
        songs: Vec<SongRef>,
    },
    Error(ApiError),
}

/// The browser build has no worker thread and no way to reach the API (it sends no CORS
/// headers), so the service is never started there; this only gives `spawn` a transport.
#[cfg(target_arch = "wasm32")]
struct Offline;

#[cfg(target_arch = "wasm32")]
impl Transport for Offline {
    fn get(&mut self, _url: &str, _bearer: &str) -> Result<crate::api::HttpResponse, ApiError> {
        Err(ApiError::Network(
            "Hooktheory is not available in the browser.".into(),
        ))
    }
    fn post_json(&mut self, _url: &str, _body: &str) -> Result<crate::api::HttpResponse, ApiError> {
        Err(ApiError::Network(
            "Hooktheory is not available in the browser.".into(),
        ))
    }
}

/// Handle to the worker thread. Dropping it stops the worker.
pub struct Service {
    tx: Option<Sender<Request>>,
    rx: Receiver<Reply>,
    handle: Option<JoinHandle<()>>,
}

impl Service {
    /// Start a worker that talks to the real API and the system's secure store.
    pub fn spawn() -> Self {
        #[cfg(not(target_arch = "wasm32"))]
        return Self::spawn_with(UreqTransport::new, SystemStore);
        #[cfg(target_arch = "wasm32")]
        return Self::spawn_with(|| Offline, SystemStore);
    }

    /// Start a worker with a custom transport and credential store. The transport is created
    /// on the worker thread.
    pub fn spawn_with<T: Transport, F: FnOnce() -> T + Send + 'static>(
        make: F,
        store: impl CredentialStore,
    ) -> Self {
        let (req_tx, req_rx) = channel::<Request>();
        let (rep_tx, rep_rx) = channel::<Reply>();
        let handle = std::thread::Builder::new()
            .name("numerals-hooktheory".into())
            .spawn(move || {
                let mut api = Api::new(make());
                while let Ok(req) = req_rx.recv() {
                    let reply = match req {
                        Request::SignIn {
                            username,
                            password,
                            remember,
                        } => match api.sign_in(&username, &password) {
                            Ok(name) if remember => {
                                api.keep_credentials(Some((username.clone(), password.clone())));
                                match store.save(&username, &password) {
                                    Ok(()) => Reply::SignedIn {
                                        username: name,
                                        remembered: true,
                                    },
                                    Err(e) => {
                                        let _ = rep_tx.send(Reply::SignedIn {
                                            username: name,
                                            remembered: false,
                                        });
                                        Reply::StoreFailed(e)
                                    }
                                }
                            }
                            Ok(name) => Reply::SignedIn {
                                username: name,
                                remembered: false,
                            },
                            Err(e) => Reply::Error(e),
                        },
                        Request::SignInSaved => match store.load() {
                            Ok(Some((username, password))) => {
                                match api.sign_in(&username, &password) {
                                    Ok(name) => {
                                        api.keep_credentials(Some((username, password)));
                                        Reply::SignedIn {
                                            username: name,
                                            remembered: true,
                                        }
                                    }
                                    Err(e) => {
                                        // A changed password: stop trying it every launch.
                                        if e == ApiError::BadCredentials {
                                            let _ = store.delete();
                                        }
                                        Reply::Error(e)
                                    }
                                }
                            }
                            Ok(None) => Reply::NothingSaved,
                            Err(e) => Reply::StoreFailed(e),
                        },
                        Request::SignOut => {
                            api.sign_out();
                            match store.delete() {
                                Ok(()) => Reply::SignedOut,
                                Err(e) => {
                                    let _ = rep_tx.send(Reply::SignedOut);
                                    Reply::StoreFailed(e)
                                }
                            }
                        }
                        Request::Nodes { path, mode } => match api.nodes(path.as_deref(), mode) {
                            Ok(nodes) => Reply::Nodes { path, nodes },
                            Err(e) => Reply::Error(e),
                        },
                        Request::Songs { path, page, mode } => match api.songs(&path, page, mode) {
                            Ok(songs) => Reply::Songs { path, page, songs },
                            Err(e) => Reply::Error(e),
                        },
                    };
                    if rep_tx.send(reply).is_err() {
                        break;
                    }
                }
            })
            .ok();
        Service {
            tx: Some(req_tx),
            rx: rep_rx,
            handle,
        }
    }

    /// Queue a request. Returns false if the worker is gone.
    pub fn send(&self, req: Request) -> bool {
        self.tx.as_ref().is_some_and(|tx| tx.send(req).is_ok())
    }

    /// Take the next reply, if one is ready.
    pub fn try_recv(&self) -> Option<Reply> {
        self.rx.try_recv().ok()
    }
}

impl Drop for Service {
    fn drop(&mut self) {
        // Closing the channel ends the worker loop. Do not join: a request may be mid-flight
        // and the editor must not block on the network.
        self.tx.take();
        self.handle.take();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::HttpResponse;
    use crate::credentials::MemoryStore;
    use std::time::Duration;
    use web_time::Instant;

    struct Canned;
    impl Transport for Canned {
        fn get(&mut self, _url: &str, _bearer: &str) -> Result<HttpResponse, ApiError> {
            Ok(HttpResponse {
                status: 200,
                body: r#"[{"chord_ID":"1","chord_HTML":"I","probability":0.2,"child_path":"1"}]"#
                    .into(),
                retry_after: None,
            })
        }
        fn post_json(&mut self, _url: &str, _body: &str) -> Result<HttpResponse, ApiError> {
            Ok(HttpResponse {
                status: 200,
                body: r#"{"username":"u","activkey":"k"}"#.into(),
                retry_after: None,
            })
        }
    }

    fn wait(s: &Service) -> Reply {
        let start = Instant::now();
        loop {
            if let Some(r) = s.try_recv() {
                return r;
            }
            assert!(start.elapsed() < Duration::from_secs(5), "no reply");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn round_trip_through_worker() {
        let s = Service::spawn_with(|| Canned, MemoryStore::default());
        s.send(Request::Nodes {
            path: None,
            mode: Mode::Major,
        });
        assert_eq!(wait(&s), Reply::Error(ApiError::NotSignedIn));
        s.send(Request::SignIn {
            username: "u".into(),
            password: "p".into(),
            remember: false,
        });
        assert_eq!(
            wait(&s),
            Reply::SignedIn {
                username: "u".into(),
                remembered: false,
            }
        );
        s.send(Request::Nodes {
            path: None,
            mode: Mode::Major,
        });
        assert!(matches!(wait(&s), Reply::Nodes { nodes, .. } if nodes.len() == 1));
    }

    #[test]
    fn remember_me_saves_signs_in_again_and_forgets() {
        let store = MemoryStore::default();
        let s = Service::spawn_with(|| Canned, store.clone());
        s.send(Request::SignInSaved);
        assert_eq!(wait(&s), Reply::NothingSaved);
        s.send(Request::SignIn {
            username: "u".into(),
            password: "p".into(),
            remember: true,
        });
        assert!(matches!(
            wait(&s),
            Reply::SignedIn {
                remembered: true,
                ..
            }
        ));
        assert_eq!(
            store.load().unwrap(),
            Some(("u".to_string(), "p".to_string()))
        );
        // A new session (the next launch) signs in from the store.
        let s2 = Service::spawn_with(|| Canned, store.clone());
        s2.send(Request::SignInSaved);
        assert!(matches!(
            wait(&s2),
            Reply::SignedIn {
                remembered: true,
                ..
            }
        ));
        s2.send(Request::SignOut);
        assert_eq!(wait(&s2), Reply::SignedOut);
        assert_eq!(store.load().unwrap(), None);
    }

    #[test]
    fn debug_redacts_password() {
        let r = Request::SignIn {
            username: "u".into(),
            password: "hunter2".into(),
            remember: true,
        };
        assert!(!format!("{r:?}").contains("hunter2"));
    }
}
