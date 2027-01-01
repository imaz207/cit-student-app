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
/// Emitted on Android when the app moves to the background while a PIN is set.
pub const EVENT_APP_LOCK: &str = "app-lock";
/// Emitted on Android when the system back button is pressed.
pub const EVENT_ANDROID_BACK: &str = "android-back";

/// Process-wide sync locks shared by the app state and the Android background
/// worker (which runs in the same process when WorkManager executes).
static SYNC_LOCK: AsyncMutex<()> = AsyncMutex::const_new(());
static ANNOUNCEMENTS_LOCK: AsyncMutex<()> = AsyncMutex::const_new(());

/// Serialises portal syncs (login, startup refresh, manual sync, AI sync tool,
/// Android background worker).
pub fn sync_lock() -> &'static AsyncMutex<()> {
    &SYNC_LOCK
}

/// Serialises announcements syncs (manual + background reminders).
pub fn announcements_lock() -> &'static AsyncMutex<()> {
    &ANNOUNCEMENTS_LOCK
}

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
    /// `true` while the optional PIN lock is engaged. Data commands refuse to
    /// run until the PIN is verified.
    pub locked: AtomicBool,
    /// In-memory exponential throttle for wrong PIN attempts.
    pub pin_throttle: crate::security::PinThrottle,
    pub active_turn: Mutex<Option<ActiveTurn>>,
    /// Token + notifier for the hidden print window currently rendering a PDF
    /// (desktop) or for the pending Android in-app print job.
    pub print_ready: Mutex<Option<PrintSlot>>,
}

/// A pending print job. Desktop resolves a oneshot channel; Android keeps the
/// target file information until the in-app print document is ready.
pub struct PrintSlot {
    pub token: String,
    /// Desktop: notifies the hidden window waiter.
    pub notify: Option<tokio::sync::oneshot::Sender<()>>,
    /// Android: output target.
    pub target: Option<crate::pdf::PrintTarget>,
}

impl AppState {
    pub fn is_locked(&self) -> bool {
        self.locked.load(Ordering::SeqCst)
    }

    pub fn set_locked(&self, locked: bool) {
        self.locked.store(locked, Ordering::SeqCst);
    }

    /// Cancel the active assistant turn, if any. Does not require the app to
    /// be unlocked so it can be used by lock/logout/account-deletion paths.
    pub fn cancel_active_turn(&self) {
        if let Some(turn) = self
            .active_turn
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
        {
            turn.cancel.cancel();
        }
    }

    /// Cancel a pending PDF export window/job and remove any reserved target
    /// file. Dropping the waiter wakes desktop export waits immediately.
    pub fn cancel_pending_print(&self) {
        let pending = {
            let mut slot = self.print_ready.lock().unwrap_or_else(|e| e.into_inner());
            slot.take()
        };
        if let Some(slot) = pending {
            if let Some(target) = slot.target {
                let _ = std::fs::remove_file(target.path);
            }
        }
    }

    /// Engage the PIN lock and stop any assistant generation immediately.
    pub fn engage_lock(&self) {
        self.cancel_active_turn();
        self.cancel_pending_print();
        self.set_locked(true);
    }
}
