//! Hooktheory import for Numerals.
//!
//! Uses the public Hooktheory Trends API to build a progression one chord at a time from the
//! most common next chords, list songs that use it, and import it. The API does not return a
//! given song's chords, and its terms forbid scraping, so nothing here reads song pages.
//!
//! The short-lived token is kept in memory only, never in the host project. The password is
//! sent to sign in and dropped, unless the user asks to be remembered: then it is kept in the
//! operating system's secure store (see [`credentials`]) and in the worker's memory, to sign in
//! again when the token is rejected.

pub mod api;
pub mod chords;
pub mod credentials;
#[cfg(not(target_arch = "wasm32"))]
pub mod http;
pub mod service;

pub use api::{Api, ApiError, Node, SongRef};
pub use chords::{chord_id, html_to_text, node_chord};
pub use credentials::{CredentialStore, MemoryStore, SystemStore};
pub use service::{Reply, Request, Service};
