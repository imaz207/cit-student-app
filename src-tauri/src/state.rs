//! Shared application state managed by Tauri.

use std::sync::{Arc, Mutex};

use cit_ai::AssistantService;
use cit_core::CitService;
use tokio::sync::Mutex as AsyncMutex;
use tokio_util::sync::CancellationToken;

/// Event names used between the Rust backend and the Svelte frontend.
pub const EVENT_SYNC: &str = "sync-event";
pub const EVENT_ASSISTANT: &str = "assistant-event";
pub const EVENT_NAVIGATE: &str = "navigate";

/// The assistant turn currently being generated (at most one at a time).
pub struct ActiveTurn {
    pub id: String,
    pub cancel: CancellationToken,
}

pub struct AppState {
    pub cit: Arc<CitService>,
    pub assistant: Arc<AssistantService>,
    /// Serialises portal syncs (login, startup refresh, manual sync, AI sync tool).
    pub sync_lock: Arc<AsyncMutex<()>>,
    pub active_turn: Mutex<Option<ActiveTurn>>,
    /// Token + notifier for the hidden print window currently rendering a PDF.
    pub print_ready: Mutex<Option<(String, tokio::sync::oneshot::Sender<()>)>>,
}
