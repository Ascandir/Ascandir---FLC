//! Keeps every file a Foundry VTT server delivers on disk and answers for it without asking the
//! server again.
//!
//! This crate knows nothing about Tauri or CEF, so all of it can be tested with a plain
//! `cargo test`. `Cache::handle` receives a request and returns the response, or `None` when the
//! request has to go to the server as usual.
//!
//! Freshness:
//! - *Media* (maps, tokens, sounds, fonts) is always answered from disk. The page checks what it
//!   used in the background and tells the user when something changed on the server.
//! - *Code* (scripts, styles, translations, templates) is only answered from disk once it was
//!   compared with the server since the last login page. Old scripts after an update are worse than
//!   a slow start, so everything unchecked goes to the server like in a normal browser.

mod protocol;
mod store;

pub use protocol::{Body, Request, Response, TOKEN_HEADER};
pub use store::{Cache, Kind, OriginStats, kind_of};
