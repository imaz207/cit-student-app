//! CIT Student app backend (Tauri 2, Windows + Android).
//!
//! All portal and AI logic lives in `cit-core` and `cit-ai`; this crate only
//! wires them to the webview through commands and events, plus the optional
//! platform integrations (Windows tray/notifications/background reminders and
//! Android keystore secrets, lifecycle lock, alarms, WorkManager and PDF
//! export).

#[cfg(target_os = "android")]
mod android_bg;
mod backend;
mod calendar;
mod commands;
pub mod error;
mod panic_guard;
pub mod pdf;
mod reminders;
mod schedule;
mod security;
pub mod state;
pub mod update;

use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

#[cfg(not(target_os = "android"))]
use tauri::menu::{Menu, MenuItem};
#[cfg(not(target_os = "android"))]
use tauri::tray::TrayIconBuilder;
use tauri::Manager;
#[cfg(not(target_os = "android"))]
use tauri::{Emitter, WindowEvent};

use cit_ai::AssistantService;
use cit_core::announcements::AnnouncementService;
use cit_core::secrets::SecretStore;
#[cfg(not(target_os = "android"))]
use cit_core::secrets::WindowsSecretStore;
use cit_core::store::Store;
use cit_core::CitService;

use crate::state::AppState;
#[cfg(not(target_os = "android"))]
use crate::state::EVENT_TRAY_SYNC;

/// Directory holding the SQLite database and exports.
#[cfg(not(target_os = "android"))]
fn data_dir(app: &tauri::AppHandle) -> PathBuf {
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        return PathBuf::from(local).join("cit-student-app");
    }
    app.path()
        .app_local_data_dir()
        .unwrap_or_else(|_| PathBuf::from(".cit-data"))
}

#[cfg(target_os = "android")]
fn data_dir(app: &tauri::AppHandle) -> PathBuf {
    cit_mobile::files_dir().unwrap_or_else(|_| {
        app.path()
            .app_local_data_dir()
            .unwrap_or_else(|_| PathBuf::from(".cit-data"))
    })
}

#[cfg(not(target_os = "android"))]
fn show_main_window(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

#[cfg(not(target_os = "android"))]
fn setup_tray(app: &tauri::App) -> tauri::Result<()> {
    let show_item = MenuItem::with_id(app, "show", "إظهار التطبيق", true, None::<&str>)?;
    let sync_item = MenuItem::with_id(app, "sync", "تحديث البيانات", true, None::<&str>)?;
    let quit_item = MenuItem::with_id(app, "quit", "خروج", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show_item, &sync_item, &quit_item])?;

    let mut builder = TrayIconBuilder::with_id("main-tray")
        .menu(&menu)
        .tooltip("تطبيق الطالب — CIT Student")
        .on_menu_event(|app, event| match event.id().as_ref() {
            "show" => show_main_window(app),
            "sync" => {
                show_main_window(app);
                let _ = app.emit(EVENT_TRAY_SYNC, ());
            }
            "quit" => app.exit(0),
            _ => {}
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default();

    #[cfg(not(target_os = "android"))]
    let builder = builder
        // Must be the first plugin: a second launch focuses the running app.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            show_main_window(app);
        }))
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .plugin(tauri_plugin_notification::init());

    #[cfg(target_os = "android")]
    let builder = builder.plugin(cit_mobile::init());

    let builder = builder.plugin(tauri_plugin_opener::init()).setup(|app| {
        // Cache Tauri's Android context before any JNI helper (secret store,
        // files dir, alarms) runs during setup.
        #[cfg(target_os = "android")]
        let _ = cit_mobile::cache_ndk_context();
        let dir = data_dir(app.handle());
        std::fs::create_dir_all(&dir)?;
        let db_path = dir.join("cit.db");
        let store = Arc::new(Store::open(&db_path)?);

        #[cfg(target_os = "android")]
        let secrets: Arc<dyn SecretStore> = Arc::new(cit_mobile::AndroidSecretStore);
        #[cfg(not(target_os = "android"))]
        let secrets: Arc<dyn SecretStore> = Arc::new(WindowsSecretStore);

        // Fail closed: if the OS secret store cannot be read at startup, assume
        // the app is locked rather than exposing protected data.
        let locked = security::has_pin(secrets.as_ref()).unwrap_or(true);
        let announcements = Arc::new(AnnouncementService::new(store.clone())?);
        let cit = Arc::new(CitService::new(store.clone(), secrets.clone()));
        let assistant = Arc::new(AssistantService::new(store, secrets));
        app.manage(AppState {
            cit,
            assistant,
            announcements,
            locked: AtomicBool::new(locked),
            pin_throttle: security::PinThrottle::new(),
            active_turn: Mutex::new(None),
            print_ready: Mutex::new(None),
        });

        #[cfg(not(target_os = "android"))]
        {
            setup_tray(app)?;
            reminders::spawn_loop(app.handle().clone());
        }

        #[cfg(target_os = "android")]
        {
            android_bg::set_app_handle(app.handle().clone());
            let settings = reminders::load_settings(&app.state::<AppState>().cit.store);
            let _ = cit_mobile::background_sync_set_enabled(settings.enabled);
            android_bg::refresh_schedule(app.state::<AppState>().inner());
        }

        Ok(())
    });

    #[cfg(not(target_os = "android"))]
    let builder = builder.on_window_event(|window, event| {
        if let WindowEvent::CloseRequested { api, .. } = event {
            if window.label() != "main" {
                return;
            }
            let app = window.app_handle();
            let state = app.state::<AppState>();
            let settings = reminders::load_settings(&state.cit.store);
            // With reminders/background enabled, closing hides to the tray.
            if settings.enabled {
                api.prevent_close();
                let _ = window.hide();
            }
        }
    });

    let run_result = builder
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
            commands::announcements_cached,
            commands::announcements_sync,
            commands::announcements_open,
            commands::study_settings_get,
            commands::study_settings_set,
            commands::absence_report,
            commands::today_briefing,
            commands::gpa_overview,
            commands::gpa_simulate,
            commands::calendar_export,
            commands::reminders_settings_get,
            commands::reminders_settings_set,
            commands::reminder_test,
            commands::security_status,
            commands::security_set_pin,
            commands::security_clear_pin,
            commands::security_verify_pin,
            commands::security_lock,
            commands::runtime_info,
            commands::android_request_reminder_permissions,
            commands::android_exit_app,
            pdf::export_pdf,
            pdf::begin_export_pdf,
            pdf::print_ready,
            pdf::open_exported_file,
            pdf::share_exported_file,
            update::check_update,
            update::open_latest_release,
            update::open_feedback,
        ])
        .run(tauri::generate_context!());
    if let Err(err) = run_result {
        // Avoid panicking across the runtime/FFI boundary; report the failure
        // and let the caller unwind/exit cleanly.
        eprintln!("error while running CIT Student app: {err}");
    }
}
