//! Hooktheory import for Numerals.
//!
//! Uses the public Hooktheory Trends API to build a progression one chord at a time from the
//! most common next chords, list songs that use it, and import it. The API does not return a
//! given song's chords, and its terms forbid scraping, so nothing here reads song pages.
//!
//! The user's password is sent once to sign in and never stored; the short-lived token is kept
//! in memory only, never in the host project.

pub mod api;
pub mod chords;
pub mod http;
pub mod service;

pub use api::{Api, ApiError, Node, SongRef};
pub use chords::{html_to_text, node_chord};
pub use service::{Reply, Request, Service};
