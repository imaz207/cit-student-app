//! CIT Student desktop app backend (Tauri 2).
//!
//! All portal and AI logic lives in `cit-core` and `cit-ai`; this crate only
//! wires them to the webview through commands and events.

mod backend;
mod commands;
pub mod error;
pub mod pdf;
pub mod state;
pub mod update;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use tauri::Manager;

use cit_ai::AssistantService;
use cit_core::secrets::{SecretStore, WindowsSecretStore};
use cit_core::store::Store;
use cit_core::CitService;

use crate::state::AppState;

/// Directory holding the SQLite database (shared with `cit-cli`).
fn data_dir(app: &tauri::AppHandle) -> PathBuf {
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        return PathBuf::from(local).join("cit-student-app");
    }
    app.path()
        .app_local_data_dir()
        .unwrap_or_else(|_| PathBuf::from(".cit-data"))
}

pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let dir = data_dir(app.handle());
            std::fs::create_dir_all(&dir)?;
            let db_path = dir.join("cit.db");
            let store = Arc::new(Store::open(&db_path)?);
            let secrets: Arc<dyn SecretStore> = Arc::new(WindowsSecretStore);
            let cit = Arc::new(CitService::new(store.clone(), secrets.clone()));
            let assistant = Arc::new(AssistantService::new(store, secrets));
            app.manage(AppState {
                cit,
                assistant,
                sync_lock: Arc::new(tokio::sync::Mutex::new(())),
                active_turn: Mutex::new(None),
                print_ready: Mutex::new(None),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::bootstrap,
            commands::get_cached,
            commands::login,
            commands::login_saved,
            commands::sync_now,
            commands::logout,
            commands::list_accounts,
            commands::forget_account,
            commands::assistant_state,
            commands::assistant_save_settings,
            commands::assistant_save_api_key,
            commands::assistant_delete_api_key,
            commands::assistant_has_api_key,
            commands::assistant_test_connection,
            commands::assistant_list_models,
            commands::assistant_list_conversations,
            commands::assistant_conversation_messages,
            commands::assistant_rename_conversation,
            commands::assistant_delete_conversation,
            commands::assistant_active_turn,
            commands::assistant_send,
            commands::assistant_cancel,
            pdf::export_pdf,
            pdf::print_ready,
            pdf::open_exported_file,
            update::check_update,
            update::open_latest_release,
        ])
        .run(tauri::generate_context!())
        .expect("error while running CIT Student app");
}
