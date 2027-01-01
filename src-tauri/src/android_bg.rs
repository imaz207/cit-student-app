//! Android JNI bridge for lifecycle hooks and WorkManager background sync.
//!
//! `app.cit.mobile.NativeBridge` declares the native methods implemented here:
//! - `onBackground` / `onForeground` / `onBackPressed` forward Android
//!   lifecycle and back-button events to the running Tauri app;
//! - `runBackgroundSync` runs in a WorkManager worker process (possibly with
//!   no activity alive), opens the SQLite database and app secret store
//!   directly, performs the optional background portal/announcements sync and
//!   returns the notifications + reminder schedule as JSON.
//!
//! All notification texts are generic and never include grades, names, IDs or
//! course details.

use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use chrono::Local;
use jni::objects::{JClass, JObject};
use jni::sys::{jboolean, jstring};
use jni::JNIEnv;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use cit_core::announcements::AnnouncementService;
use cit_core::secrets::SecretStore;
use cit_core::store::Store;
use cit_core::CitService;

use crate::panic_guard::guard_panic;
use crate::reminders::{self, CHANGE_MESSAGES};
use crate::schedule::{
    compute_schedule, stable_id, NotificationPayload, ScheduledReminder, CHANNEL_UPDATES,
};
use crate::security;
use crate::state::{AppState, EVENT_ANDROID_BACK, EVENT_APP_LOCK};

static APP_HANDLE: OnceLock<AppHandle> = OnceLock::new();

/// Stores the running app handle so native lifecycle callbacks can reach the
/// managed state. Called once during Tauri setup.
pub fn set_app_handle(handle: AppHandle) {
    let _ = APP_HANDLE.set(handle);
}

/// Recomputes the Android reminder alarms from the current cache/settings and
/// replaces the native AlarmManager schedule. Safe to call from any thread.
pub fn refresh_schedule(state: &AppState) {
    let settings = reminders::load_settings(&state.cit.store);
    let schedule = if settings.enabled {
        let cached = state.cit.startup_state().ok().and_then(|s| s.cached);
        compute_schedule(cached.as_ref(), &settings, Local::now().naive_local())
    } else {
        Vec::new()
    };
    if let Ok(json) = serde_json::to_string(&schedule) {
        let _ = cit_mobile::reminders_replace(&json);
    }
}

#[derive(Debug, Serialize)]
struct BackgroundResult {
    enabled: bool,
    notifications: Vec<NotificationPayload>,
    schedule: Vec<ScheduledReminder>,
    /// Ask WorkManager to retry (still gated by the persisted backoff state).
    retry: bool,
}

fn disabled_result() -> String {
    serde_json::to_string(&BackgroundResult {
        enabled: false,
        notifications: Vec::new(),
        schedule: Vec::new(),
        retry: false,
    })
    .unwrap_or_else(|_| "{}".to_string())
}

/// Runs the background pass. Called from Kotlin `BackgroundSyncWorker` on a
/// WorkManager thread. Returns JSON; `{}` signals a transient failure so the
/// worker retries without clearing the existing schedule.
fn run_background_sync(online: bool) -> String {
    match run_background_sync_inner(online) {
        Ok(json) => json,
        Err(_) => "{}".to_string(),
    }
}

fn run_background_sync_inner(online: bool) -> Result<String, String> {
    let dir = cit_mobile::files_dir().map_err(|e| e.to_string())?;
    let db_path = dir.join("cit.db");
    if !db_path.exists() {
        return Ok(disabled_result());
    }
    let store = Arc::new(Store::open(&db_path).map_err(|e| e.to_string())?);
    let settings = reminders::load_settings(&store);
    if !settings.enabled {
        return Ok(disabled_result());
    }

    let mut notifications: Vec<NotificationPayload> = Vec::new();
    let secrets: Arc<dyn SecretStore> = Arc::new(cit_mobile::AndroidSecretStore);
    let cit = CitService::new(store.clone(), secrets);
    let announcements = AnnouncementService::new(store.clone()).map_err(|e| e.to_string())?;

    let now = cit_core::now_unix();
    let due = online && reminders::sync_due(&store, now);
    let mut retry = false;

    if due {
        reminders::note_sync_attempt(&store, now);
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|e| e.to_string())?;

        let mut cycle_ok = false;
        if let Some(account_id) = reminders::active_account_id(&store) {
            // ---- portal sync + generic change notifications
            let baseline_raw = store
                .meta_get(&reminders::sections_baseline_key(&account_id))
                .ok()
                .flatten();
            let portal_result = rt.block_on(async {
                let _guard = crate::state::sync_lock().lock().await;
                cit.sync_last(None).await
            });
            let portal_ok = reminders::portal_sync_succeeded(&portal_result);
            if portal_ok {
                let after = reminders::section_hashes(&store, &account_id);
                if settings.changes {
                    if let Some(before) = baseline_raw
                        .as_deref()
                        .and_then(|s| serde_json::from_str::<HashMap<String, String>>(s).ok())
                    {
                        for (section, title, body) in CHANGE_MESSAGES {
                            if let (Some(old), Some(new)) =
                                (before.get(section), after.get(section))
                            {
                                if old != new {
                                    notifications.push(NotificationPayload {
                                        id: stable_id(&format!("change:{section}:{now}")),
                                        channel: CHANNEL_UPDATES,
                                        title: title.to_string(),
                                        body: body.to_string(),
                                    });
                                }
                            }
                        }
                    }
                }
                if let Ok(json) = serde_json::to_string(&after) {
                    let _ = store.meta_set_if_account_exists(
                        &account_id,
                        &reminders::sections_baseline_key(&account_id),
                        &json,
                    );
                }

                // ---- announcements sync + generic new-announcement notifications
                let baseline_ann = store
                    .meta_get(&reminders::announcement_baseline_key(&account_id))
                    .ok()
                    .flatten()
                    .and_then(|v| v.parse::<i64>().ok());
                let sync_result = rt.block_on(async {
                    let _guard = crate::state::announcements_lock().lock().await;
                    announcements.sync().await
                });
                cycle_ok = match sync_result {
                    Ok(result) => {
                        let max_id = result.items.iter().map(|a| a.id).max().unwrap_or(0);
                        if let Some(base) = baseline_ann {
                            if settings.announcements {
                                let mut fresh: Vec<_> =
                                    result.items.iter().filter(|a| a.id > base).collect();
                                fresh.sort_by_key(|a| a.id);
                                for a in fresh.into_iter().take(3) {
                                    notifications.push(NotificationPayload {
                                        id: stable_id(&format!("announcement:{}", a.id)),
                                        channel: CHANNEL_UPDATES,
                                        title: "إعلان جديد من الكلية".to_string(),
                                        body: "نُشر إعلان جديد. افتح التطبيق للاطلاع على التفاصيل."
                                            .to_string(),
                                    });
                                }
                            }
                        }
                        let _ = store.meta_set_if_account_exists(
                            &account_id,
                            &reminders::announcement_baseline_key(&account_id),
                            &max_id.to_string(),
                        );
                        true
                    }
                    Err(_) => false,
                };
            }
        } else {
            // The selected account was removed between the due check and the
            // sync; nothing to do and no failure to retry.
            cycle_ok = true;
        }
        let finished = cit_core::now_unix();
        if cycle_ok {
            reminders::note_sync_success(&store, finished);
        } else {
            reminders::note_sync_failure(&store, finished);
            retry = true;
        }
    } else if online && reminders::retry_pending(&store, now) {
        // A previous failure scheduled a retry later; keep WorkManager
        // retrying while the persisted backoff blocks actual network work.
        retry = true;
    }

    let cached = cit.startup_state().ok().and_then(|s| s.cached);
    let schedule = compute_schedule(cached.as_ref(), &settings, Local::now().naive_local());
    serde_json::to_string(&BackgroundResult {
        enabled: true,
        notifications,
        schedule,
        retry,
    })
    .map_err(|e| e.to_string())
}

// ----------------------------------------------------------------- JNI hooks

#[no_mangle]
pub extern "system" fn Java_app_cit_mobile_NativeBridge_onBackground(_env: JNIEnv, _class: JClass) {
    let _ = guard_panic(|| {
        let Some(app) = APP_HANDLE.get() else {
            return;
        };
        let Some(state) = app.try_state::<AppState>() else {
            return;
        };
        // Fail closed: if the secret store cannot be read, assume a PIN exists
        // and lock the app rather than leaving protected data exposed.
        let has_pin = security::has_pin(state.cit.secrets.as_ref()).unwrap_or(true);
        if !has_pin {
            return;
        }
        if let Some(turn) = state
            .active_turn
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
        {
            turn.cancel.cancel();
        }
        state.set_locked(true);
        let _ = app.emit(EVENT_APP_LOCK, true);
    });
}

#[no_mangle]
pub extern "system" fn Java_app_cit_mobile_NativeBridge_onForeground(_env: JNIEnv, _class: JClass) {
    let _ = guard_panic(|| {
        let Some(app) = APP_HANDLE.get() else {
            return;
        };
        let handle = app.clone();
        std::thread::spawn(move || {
            if let Some(state) = handle.try_state::<AppState>() {
                refresh_schedule(state.inner());
            }
        });
    });
}

#[no_mangle]
pub extern "system" fn Java_app_cit_mobile_NativeBridge_onBackPressed(
    _env: JNIEnv,
    _class: JClass,
) {
    let _ = guard_panic(|| {
        if let Some(app) = APP_HANDLE.get() {
            let _ = app.emit(EVENT_ANDROID_BACK, true);
        }
    });
}

#[no_mangle]
pub extern "system" fn Java_app_cit_mobile_NativeBridge_runBackgroundSync(
    mut env: JNIEnv,
    _class: JClass,
    context: JObject,
    online: jboolean,
) -> jstring {
    // A cold WorkManager/BootReceiver process has no Activity, so cache the
    // application context passed from Kotlin for the JNI helpers/secret store.
    let _ = guard_panic(|| cit_mobile::cache_context(&mut env, &context));
    let json = guard_panic(|| run_background_sync(online != 0)).unwrap_or_else(|| "{}".to_string());
    match env.new_string(json) {
        Ok(s) => s.into_raw(),
        Err(_) => std::ptr::null_mut(),
    }
}
