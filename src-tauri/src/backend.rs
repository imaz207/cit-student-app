//! Tauri implementation of the assistant's `ToolBackend`: reads the portal
//! cache, runs portal syncs and asks the frontend to navigate.

use std::sync::Arc;

use async_trait::async_trait;
use serde::Serialize;
use serde_json::Value;
use tauri::{AppHandle, Emitter};
use tokio::sync::Mutex as AsyncMutex;

use cit_ai::tools::{SyncToolOutcome, ToolBackend};
use cit_core::service::CachedData;
use cit_core::sync::SyncEvent;
use cit_core::CitService;

use crate::state::EVENT_NAVIGATE;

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
    sync_lock: Arc<AsyncMutex<()>>,
}

impl TauriBackend {
    pub fn new(
        cit: Arc<CitService>,
        account_id: String,
        app: AppHandle,
        sync_lock: Arc<AsyncMutex<()>>,
    ) -> Self {
        Self {
            cit,
            account_id,
            app,
            sync_lock,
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
        let _guard = self.sync_lock.lock().await;
        let app = self.app.clone();
        let progress = move |ev: SyncEvent| {
            let _ = app.emit(crate::state::EVENT_SYNC, &ev);
        };
        match self.cit.sync_now(&self.account_id, Some(&progress)).await {
            Ok(report) => SyncToolOutcome::from_report(&report),
            Err(e) => {
                SyncToolOutcome::failure(format!("تعذر تحديث البيانات: {e}"), e.code().to_string())
            }
        }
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
}
