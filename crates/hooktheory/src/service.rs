//! A background worker that owns the API session, so network calls never block the editor.
//! The editor sends [`Request`]s and polls for [`Reply`]s each frame.

use crate::api::{Api, ApiError, Node, SongRef, Transport};
use crate::http::UreqTransport;
use numerals_theory::Mode;
use std::fmt;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;

pub enum Request {
    SignIn {
        username: String,
        password: String,
    },
    SignOut,
    /// Next chords after `path` (`None` for the first chord).
    Nodes {
        path: Option<String>,
        mode: Mode,
    },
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
            Request::SignIn { username, .. } => write!(
                f,
                "SignIn {{ username: {username:?}, password: <redacted> }}"
            ),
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
    },
    SignedOut,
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

/// Handle to the worker thread. Dropping it stops the worker.
pub struct Service {
    tx: Option<Sender<Request>>,
    rx: Receiver<Reply>,
    handle: Option<JoinHandle<()>>,
}

impl Service {
    /// Start a worker that talks to the real API.
    pub fn spawn() -> Self {
        Self::spawn_with(UreqTransport::new)
    }

    /// Start a worker with a custom transport. The transport is created on the worker thread.
    pub fn spawn_with<T: Transport, F: FnOnce() -> T + Send + 'static>(make: F) -> Self {
        let (req_tx, req_rx) = channel::<Request>();
        let (rep_tx, rep_rx) = channel::<Reply>();
        let handle = std::thread::Builder::new()
            .name("numerals-hooktheory".into())
            .spawn(move || {
                let mut api = Api::new(make());
                while let Ok(req) = req_rx.recv() {
                    let reply = match req {
                        Request::SignIn { username, password } => {
                            let r = api.sign_in(&username, &password);
                            drop(password);
                            match r {
                                Ok(username) => Reply::SignedIn { username },
                                Err(e) => Reply::Error(e),
                            }
                        }
                        Request::SignOut => {
                            api.sign_out();
                            Reply::SignedOut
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
    use std::time::{Duration, Instant};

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
        let s = Service::spawn_with(|| Canned);
        s.send(Request::Nodes {
            path: None,
            mode: Mode::Major,
        });
        assert_eq!(wait(&s), Reply::Error(ApiError::NotSignedIn));
        s.send(Request::SignIn {
            username: "u".into(),
            password: "p".into(),
        });
        assert_eq!(
            wait(&s),
            Reply::SignedIn {
                username: "u".into()
            }
        );
        s.send(Request::Nodes {
            path: None,
            mode: Mode::Major,
        });
        assert!(matches!(wait(&s), Reply::Nodes { nodes, .. } if nodes.len() == 1));
    }

    #[test]
    fn debug_redacts_password() {
        let r = Request::SignIn {
            username: "u".into(),
            password: "hunter2".into(),
        };
        assert!(!format!("{r:?}").contains("hunter2"));
    }
}
