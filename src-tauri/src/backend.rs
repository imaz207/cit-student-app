//! Tauri implementation of the assistant's `ToolBackend`: reads the portal
//! cache, runs portal syncs, exposes cached announcements and study helpers,
//! carries the current screen context and asks the frontend to navigate.

use std::sync::Arc;

use async_trait::async_trait;
use serde::Serialize;
use serde_json::Value;
use tauri::{AppHandle, Emitter};

use cit_ai::tools::{SyncToolOutcome, ToolBackend};
use cit_core::announcements::AnnouncementService;
use cit_core::models::Announcement;
use cit_core::service::CachedData;
use cit_core::study::{load_study_settings, StudySettings};
use cit_core::sync::SyncEvent;
use cit_core::CitService;

use crate::state::{announcements_lock, sync_lock, EVENT_NAVIGATE};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NavigateEvent {
    pub screen: String,
    pub params: Value,
}

pub struct TauriBackend {
    cit: Arc<CitService>,
    account_id: String,
    app: AppHandle,
    announcements: Arc<AnnouncementService>,
    screen_context: Option<String>,
}

impl TauriBackend {
    pub fn new(
        cit: Arc<CitService>,
        account_id: String,
        app: AppHandle,
        announcements: Arc<AnnouncementService>,
        screen_context: Option<String>,
    ) -> Self {
        Self {
            cit,
            account_id,
            app,
            announcements,
            screen_context,
        }
    }
}

#[async_trait]
impl ToolBackend for TauriBackend {
    async fn cached_data(&self) -> Result<CachedData, String> {
        self.cit
            .cached_data(&self.account_id)
            .map_err(|e| e.to_string())
    }

    async fn sync_now(&self) -> SyncToolOutcome {
        let outcome = {
            let _guard = sync_lock().lock().await;
            let app = self.app.clone();
            let progress = move |ev: SyncEvent| {
                let _ = app.emit(crate::state::EVENT_SYNC, &ev);
            };
            let result = self.cit.sync_now(&self.account_id, Some(&progress)).await;
            let ok =
                matches!(&result, Ok(report) if crate::reminders::sync_report_succeeded(report));
            crate::reminders::note_manual_sync_result(&self.cit.store, cit_core::now_unix(), ok);
            match result {
                Ok(report) => SyncToolOutcome::from_report(&report),
                Err(e) => SyncToolOutcome::failure(
                    format!("تعذر تحديث البيانات: {e}"),
                    e.code().to_string(),
                ),
            }
        };
        // Refresh public announcements too (best-effort; never fails the sync).
        {
            let _guard = announcements_lock().lock().await;
            let _ = self.announcements.sync().await;
        }
        outcome
    }

    fn navigate(&self, screen: &str, params: Value) -> Result<(), String> {
        self.app
            .emit(
                EVENT_NAVIGATE,
                NavigateEvent {
                    screen: screen.to_string(),
                    params,
                },
            )
            .map_err(|e| e.to_string())
    }

    fn screen_context(&self) -> Option<String> {
        self.screen_context.clone()
    }

    fn study_settings(&self) -> StudySettings {
        load_study_settings(&self.cit.store).unwrap_or_default()
    }

    async fn announcements(&self) -> Result<Vec<Announcement>, String> {
        self.announcements.cached().map_err(|e| e.to_string())
    }
}
