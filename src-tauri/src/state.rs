//! Shared application state managed by Tauri.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use cit_ai::AssistantService;
use cit_core::announcements::AnnouncementService;
use cit_core::CitService;
use tokio::sync::Mutex as AsyncMutex;
use tokio_util::sync::CancellationToken;

/// Event names used between the Rust backend and the Svelte frontend.
pub const EVENT_SYNC: &str = "sync-event";
pub const EVENT_ASSISTANT: &str = "assistant-event";
pub const EVENT_NAVIGATE: &str = "navigate";
/// Emitted from the tray menu to ask the UI to run a sync.
pub const EVENT_TRAY_SYNC: &str = "tray-sync";

/// The assistant turn currently being generated (at most one at a time).
pub struct ActiveTurn {
    pub id: String,
    pub cancel: CancellationToken,
}

pub struct AppState {
    pub cit: Arc<CitService>,
    pub assistant: Arc<AssistantService>,
    /// Public announcements board synced from `https://cit.edu.ly`.
    pub announcements: Arc<AnnouncementService>,
    /// Serialises portal syncs (login, startup refresh, manual sync, AI sync tool).
    pub sync_lock: Arc<AsyncMutex<()>>,
    /// Serialises announcements syncs (manual + background reminders).
    pub announcements_lock: Arc<AsyncMutex<()>>,
    /// `true` while the optional PIN lock is engaged. Data commands refuse to
    /// run until the PIN is verified.
    pub locked: AtomicBool,
    pub active_turn: Mutex<Option<ActiveTurn>>,
    /// Token + notifier for the hidden print window currently rendering a PDF.
    pub print_ready: Mutex<Option<(String, tokio::sync::oneshot::Sender<()>)>>,
}

impl AppState {
    pub fn is_locked(&self) -> bool {
        self.locked.load(Ordering::SeqCst)
    }

    pub fn set_locked(&self, locked: bool) {
        self.locked.store(locked, Ordering::SeqCst);
    }
}
