//! `cit-core` — everything that talks to the CIT Misrata student portal.
//!
//! The crate is UI-agnostic and framework-agnostic: it handles HTTP, the
//! authenticated session, HTML parsing, local SQLite storage and syncing.
//! It is unit-tested through HTML fixtures and can be driven from a CLI.

pub mod announcements;
pub mod client;
pub mod error;
pub mod ics;
pub mod models;
pub mod parsers;
pub mod secrets;
pub mod service;
pub mod site;
pub mod store;
pub mod study;
pub mod sync;

pub use client::{CitClient, ResultProbe};
pub use error::CoreError;
pub use service::{CachedData, CitService, SnapshotMeta, StartupState};
pub use sync::{SectionOutcome, SyncEvent, SyncReport};

/// Current unix timestamp in seconds.
pub fn now_unix() -> i64 {
    chrono::Utc::now().timestamp()
}
