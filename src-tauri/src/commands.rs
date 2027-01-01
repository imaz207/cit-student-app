//! Tauri commands exposed to the Svelte frontend.
//!
//! Commands are thin wrappers around `CitService` and `AssistantService`.
//! Secrets (portal password, AI API key) never cross this boundary back to the
//! frontend: the UI only learns whether a key is stored.

use std::sync::Arc;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use cit_ai::events::AiEvent;
use cit_ai::provider::ConnectionCheck;
use cit_ai::settings::{AiSettings, ProviderPreset};
use cit_ai::tools::ToolBackend;
use cit_ai::{AssistantService, RunRequest};
use cit_core::announcements::AnnouncementSyncResult;
use cit_core::models::{Announcement, CoursesPage};
use cit_core::service::CachedData;
use cit_core::store::{AccountRecord, ChatMessage, Conversation};
use cit_core::study::{
    self, AbsenceReport, GpaOverview, GpaSelection, GpaSimulation, StudySettings, TodayBriefing,
};
use cit_core::sync::{SyncEvent, SyncReport};

use crate::backend::TauriBackend;
use crate::calendar::{export_calendar, CalendarExportResult};
use crate::error::AppError;
use crate::reminders::{self, RemindersSettings};
use crate::security::{self, PinOutcome, SecurityStatus};
use crate::state::{ActiveTurn, AppState, EVENT_ASSISTANT, EVENT_SYNC};
#[cfg(not(target_os = "android"))]
use tauri_plugin_autostart::ManagerExt as _;
use tauri_plugin_opener::OpenerExt;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BootstrapInfo {
    pub account_id: Option<String>,
    pub cached: Option<CachedData>,
    pub locked: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AnnouncementCache {
    pub items: Vec<Announcement>,
    pub last_checked_at: Option<i64>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoginResult {
    pub report: SyncReport,
    pub cached: CachedData,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AssistantStateInfo {
    pub settings: AiSettings,
    pub has_api_key: bool,
    pub presets: Vec<ProviderPreset>,
}

/// Envelope for streamed assistant events (correlates events with a turn).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TurnEvent {
    pub turn_id: String,
    pub event: AiEvent,
}

const MAX_STUDENT_ID_CHARS: usize = 64;
const MAX_PASSWORD_BYTES: usize = 256;
const MAX_API_KEY_BYTES: usize = 4096;
const MAX_MESSAGE_CHARS: usize = 8_000;

/// Account ids are `acc_` followed by 16 lowercase hex characters.
fn valid_account_id(id: &str) -> bool {
    id.len() == 20 && id.starts_with("acc_") && id[4..].chars().all(|c| c.is_ascii_hexdigit())
}

/// API keys are single-line tokens; reject empty values, whitespace/control
/// characters and absurd lengths before they reach the OS secret store.
fn validate_api_key(raw: &str) -> Result<&str, AppError> {
    let key = raw.trim();
    if key.is_empty() {
        return Err(AppError::new("invalid_input", "أدخل مفتاح API أولاً."));
    }
    if key.len() > MAX_API_KEY_BYTES || key.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err(AppError::new(
            "invalid_input",
            "مفتاح API غير صالح. الصق المفتاح كما هو دون مسافات أو أسطر إضافية.",
        ));
    }
    Ok(key)
}

/// Validate an optional test/list API key override. Blank means "use the
/// stored key" (if any); non-blank must pass the same validation as saving.
fn validate_optional_api_key(raw: Option<&str>) -> Result<Option<&str>, AppError> {
    match raw.map(str::trim) {
        None | Some("") => Ok(None),
        Some(key) => validate_api_key(key).map(Some),
    }
}

fn pin_throttled_error(retry_after_secs: i64) -> AppError {
    AppError::new(
        "pin_throttled",
        format!(
            "محاولات كثيرة غير صحيحة. أعد المحاولة بعد {} ثانية.",
            retry_after_secs.max(1)
        ),
    )
    .with_retry_after_secs(retry_after_secs)
}

/// Map a throttled PIN verification result to a command result. Only
/// `Correct` unlocks; errors from the secret store propagate unchanged.
fn check_pin_outcome(outcome: PinOutcome, wrong_message: &str) -> Result<(), AppError> {
    match outcome {
        PinOutcome::Correct => Ok(()),
        PinOutcome::Wrong {
            retry_after_secs: None,
        } => Err(AppError::new("invalid_pin", wrong_message)),
        PinOutcome::Wrong {
            retry_after_secs: Some(secs),
        }
        | PinOutcome::Throttled {
            retry_after_secs: secs,
        } => Err(pin_throttled_error(secs)),
    }
}

/// Reject data commands while the optional PIN lock is engaged.
pub(crate) fn ensure_unlocked(state: &AppState) -> Result<(), AppError> {
    if state.is_locked() {
        Err(AppError::new(
            "locked",
            "التطبيق مقفل. أدخل رمز القفل للمتابعة.",
        ))
    } else {
        Ok(())
    }
}

fn current_account(state: &AppState) -> Result<String, AppError> {
    state
        .cit
        .startup_state()?
        .account_id
        .ok_or_else(|| AppError::new("no_account", "لا يوجد حساب محفوظ. سجّل الدخول أولاً."))
}

fn ensure_owned_conversation(state: &AppState, conversation_id: &str) -> Result<(), AppError> {
    let account_id = current_account(state)?;
    match state.assistant.store().get_conversation(conversation_id)? {
        Some(conv) if conv.account_id == account_id => Ok(()),
        Some(_) => Err(AppError::new(
            "forbidden",
            "هذه المحادثة لا تنتمي إلى الحساب الحالي.",
        )),
        None => Err(AppError::new("not_found", "المحادثة المطلوبة غير موجودة.")),
    }
}

// ------------------------------------------------------------------ account

#[tauri::command]
pub async fn bootstrap(state: State<'_, AppState>) -> Result<BootstrapInfo, AppError> {
    if state.is_locked() {
        return Ok(BootstrapInfo {
            account_id: None,
            cached: None,
            locked: true,
        });
    }
    let startup = state.cit.startup_state()?;
    Ok(BootstrapInfo {
        account_id: startup.account_id,
        cached: startup.cached,
        locked: false,
    })
}

#[tauri::command]
pub async fn get_cached(state: State<'_, AppState>) -> Result<CachedData, AppError> {
    ensure_unlocked(&state)?;
    let startup = state.cit.startup_state()?;
    startup
        .cached
        .ok_or_else(|| AppError::new("no_account", "لا يوجد حساب محفوظ. سجّل الدخول أولاً."))
}

#[tauri::command]
pub async fn login(
    app: AppHandle,
    state: State<'_, AppState>,
    student_id: String,
    password: String,
) -> Result<LoginResult, AppError> {
    ensure_unlocked(&state)?;
    let sid = student_id.trim();
    if sid.is_empty()
        || sid.chars().count() > MAX_STUDENT_ID_CHARS
        || password.is_empty()
        || password.len() > MAX_PASSWORD_BYTES
    {
        return Err(AppError::new(
            "invalid_credentials",
            "رقم القيد أو كلمة المرور غير صحيحة.",
        ));
    }
    let _guard = crate::state::sync_lock().lock().await;
    let emitter = app.clone();
    let progress = move |ev: SyncEvent| {
        let _ = emitter.emit(EVENT_SYNC, &ev);
    };
    let result = state.cit.sign_in(sid, &password, Some(&progress)).await;
    let ok = matches!(&result, Ok(report) if reminders::sync_report_succeeded(report));
    reminders::note_manual_sync_result(&state.cit.store, cit_core::now_unix(), ok);
    let report = result?;
    let startup = state.cit.startup_state()?;
    #[cfg(target_os = "android")]
    crate::android_bg::refresh_schedule(state.inner());
    Ok(LoginResult {
        report,
        cached: startup.cached.unwrap_or_default(),
    })
}

/// One-click login to an account already saved on this device (its password
/// comes from the OS secret store, never from the webview).
#[tauri::command]
pub async fn login_saved(
    app: AppHandle,
    state: State<'_, AppState>,
    account_id: String,
) -> Result<LoginResult, AppError> {
    ensure_unlocked(&state)?;
    if !valid_account_id(&account_id) {
        return Err(AppError::new("invalid_input", "معرّف الحساب غير صالح."));
    }
    let _guard = crate::state::sync_lock().lock().await;
    let emitter = app.clone();
    let progress = move |ev: SyncEvent| {
        let _ = emitter.emit(EVENT_SYNC, &ev);
    };
    let result = state.cit.sign_in_saved(&account_id, Some(&progress)).await;
    let ok = matches!(&result, Ok(report) if reminders::sync_report_succeeded(report));
    reminders::note_manual_sync_result(&state.cit.store, cit_core::now_unix(), ok);
    let report = result?;
    let startup = state.cit.startup_state()?;
    #[cfg(target_os = "android")]
    crate::android_bg::refresh_schedule(state.inner());
    Ok(LoginResult {
        report,
        cached: startup.cached.unwrap_or_default(),
    })
}

#[tauri::command]
pub async fn sync_now(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<SyncReport>, AppError> {
    ensure_unlocked(&state)?;
    let result = {
        let _guard = crate::state::sync_lock().lock().await;
        let emitter = app.clone();
        let progress = move |ev: SyncEvent| {
            let _ = emitter.emit(EVENT_SYNC, &ev);
        };
        state.cit.sync_last(Some(&progress)).await
    };
    reminders::note_manual_sync_result(
        &state.cit.store,
        cit_core::now_unix(),
        reminders::portal_sync_succeeded(&result),
    );
    let report = result?;
    // Refresh public announcements best-effort alongside the portal sync.
    {
        let _guard = crate::state::announcements_lock().lock().await;
        let _ = state.announcements.sync().await;
    }
    #[cfg(target_os = "android")]
    crate::android_bg::refresh_schedule(state.inner());
    Ok(report)
}

#[tauri::command]
pub async fn logout(state: State<'_, AppState>) -> Result<(), AppError> {
    ensure_unlocked(&state)?;
    state.cancel_active_turn();
    state.cancel_pending_print();
    // Serialise with login/sync so signing out cannot race an in-flight sync.
    let _guard = crate::state::sync_lock().lock().await;
    state.cit.sign_out().await?;
    #[cfg(target_os = "android")]
    crate::android_bg::refresh_schedule(state.inner());
    Ok(())
}

#[tauri::command]
pub async fn list_accounts(state: State<'_, AppState>) -> Result<Vec<AccountRecord>, AppError> {
    ensure_unlocked(&state)?;
    Ok(state.cit.store.list_accounts()?)
}

#[tauri::command]
pub async fn forget_account(
    state: State<'_, AppState>,
    account_id: String,
) -> Result<(), AppError> {
    ensure_unlocked(&state)?;
    if !valid_account_id(&account_id) {
        return Err(AppError::new("invalid_input", "معرّف الحساب غير صالح."));
    }
    state.cancel_active_turn();
    state.cancel_pending_print();
    // Serialise with in-flight syncs so a background/foreground sync racing
    // with deletion can never recreate the account or its related data.
    let _guard = crate::state::sync_lock().lock().await;
    state.cit.forget_account(&account_id)?;
    reminders::clear_account_baselines(&state.cit.store, &account_id);
    #[cfg(target_os = "android")]
    crate::android_bg::refresh_schedule(state.inner());
    Ok(())
}

// ---------------------------------------------------------------- assistant

fn assistant_has_key_for_settings(state: &AppState) -> Result<bool, AppError> {
    let settings = state.assistant.settings();
    // A fresh install has no provider selected yet; there is no key to look
    // up and an empty provider id must not make assistant_state fail.
    if settings.provider_id.trim().is_empty() {
        return Ok(false);
    }
    Ok(state.assistant.has_api_key(&settings.provider_id)?)
}

#[tauri::command]
pub async fn assistant_state(state: State<'_, AppState>) -> Result<AssistantStateInfo, AppError> {
    ensure_unlocked(&state)?;
    let settings = state.assistant.settings();
    let has_api_key = assistant_has_key_for_settings(&state)?;
    Ok(AssistantStateInfo {
        settings,
        has_api_key,
        presets: AssistantService::presets().to_vec(),
    })
}

#[tauri::command]
pub async fn assistant_save_settings(
    state: State<'_, AppState>,
    settings: AiSettings,
) -> Result<AiSettings, AppError> {
    ensure_unlocked(&state)?;
    Ok(state.assistant.save_settings(&settings)?)
}

#[tauri::command]
pub async fn assistant_save_api_key(
    state: State<'_, AppState>,
    provider_id: String,
    api_key: String,
) -> Result<bool, AppError> {
    ensure_unlocked(&state)?;
    let key = validate_api_key(&api_key)?;
    state.assistant.save_api_key(&provider_id, key)?;
    Ok(state.assistant.has_api_key(&provider_id)?)
}

#[tauri::command]
pub async fn assistant_delete_api_key(
    state: State<'_, AppState>,
    provider_id: String,
) -> Result<bool, AppError> {
    ensure_unlocked(&state)?;
    state.assistant.delete_api_key(&provider_id)?;
    Ok(state.assistant.has_api_key(&provider_id)?)
}

/// Whether a key is stored for an arbitrary provider (used while editing
/// settings before they are saved).
#[tauri::command]
pub async fn assistant_has_api_key(
    state: State<'_, AppState>,
    provider_id: String,
) -> Result<bool, AppError> {
    ensure_unlocked(&state)?;
    Ok(state.assistant.has_api_key(&provider_id)?)
}

#[tauri::command]
pub async fn assistant_test_connection(
    state: State<'_, AppState>,
    settings: AiSettings,
    api_key: Option<String>,
) -> Result<ConnectionCheck, AppError> {
    ensure_unlocked(&state)?;
    let key = validate_optional_api_key(api_key.as_deref())?;
    Ok(state.assistant.test_connection(&settings, key).await?)
}

#[tauri::command]
pub async fn assistant_list_models(
    state: State<'_, AppState>,
    settings: AiSettings,
    api_key: Option<String>,
) -> Result<Vec<String>, AppError> {
    ensure_unlocked(&state)?;
    let key = validate_optional_api_key(api_key.as_deref())?;
    Ok(state.assistant.list_models(&settings, key).await?)
}

#[tauri::command]
pub async fn assistant_list_conversations(
    state: State<'_, AppState>,
) -> Result<Vec<Conversation>, AppError> {
    ensure_unlocked(&state)?;
    let account_id = current_account(&state)?;
    Ok(state.assistant.list_conversations(&account_id)?)
}

#[tauri::command]
pub async fn assistant_conversation_messages(
    state: State<'_, AppState>,
    conversation_id: String,
) -> Result<Vec<ChatMessage>, AppError> {
    ensure_unlocked(&state)?;
    ensure_owned_conversation(&state, &conversation_id)?;
    Ok(state.assistant.messages(&conversation_id)?)
}

#[tauri::command]
pub async fn assistant_rename_conversation(
    state: State<'_, AppState>,
    conversation_id: String,
    title: String,
) -> Result<(), AppError> {
    ensure_unlocked(&state)?;
    ensure_owned_conversation(&state, &conversation_id)?;
    state
        .assistant
        .rename_conversation(&conversation_id, &title)?;
    Ok(())
}

#[tauri::command]
pub async fn assistant_delete_conversation(
    state: State<'_, AppState>,
    conversation_id: String,
) -> Result<(), AppError> {
    ensure_unlocked(&state)?;
    let account_id = current_account(&state)?;
    state
        .assistant
        .delete_conversation(&account_id, &conversation_id)?;
    Ok(())
}

#[tauri::command]
pub async fn assistant_active_turn(state: State<'_, AppState>) -> Result<Option<String>, AppError> {
    ensure_unlocked(&state)?;
    let active = state.active_turn.lock().unwrap_or_else(|e| e.into_inner());
    Ok(active.as_ref().map(|t| t.id.clone()))
}

#[tauri::command]
pub async fn assistant_send(
    app: AppHandle,
    state: State<'_, AppState>,
    conversation_id: Option<String>,
    text: String,
    screen_context: Option<String>,
) -> Result<(), AppError> {
    ensure_unlocked(&state)?;
    let account_id = current_account(&state)?;
    let text = text.trim().to_string();
    if text.is_empty() {
        return Err(AppError::new("invalid_config", "اكتب رسالتك أولاً."));
    }
    if text.chars().count() > MAX_MESSAGE_CHARS {
        return Err(AppError::new(
            "invalid_input",
            format!("الرسالة طويلة جداً. اختصرها إلى {MAX_MESSAGE_CHARS} حرف كحد أقصى."),
        ));
    }

    let turn_id = uuid::Uuid::new_v4().to_string();
    let cancel = CancellationToken::new();
    {
        let mut active = state.active_turn.lock().unwrap_or_else(|e| e.into_inner());
        if active.is_some() {
            return Err(AppError::new(
                "busy",
                "هناك رد قيد التوليد. انتظر اكتماله أو أوقفه أولاً.",
            ));
        }
        *active = Some(ActiveTurn {
            id: turn_id.clone(),
            cancel: cancel.clone(),
        });
    }

    let cit = state.cit.clone();
    let assistant = state.assistant.clone();
    let announcements = state.announcements.clone();
    let (tx, mut rx) = mpsc::unbounded_channel::<AiEvent>();

    let app_for_task = app.clone();
    let turn_for_events = turn_id.clone();
    let turn_for_cleanup = turn_id.clone();

    tauri::async_runtime::spawn(async move {
        // Forward streamed events to the webview as they arrive.
        let forward_app = app_for_task.clone();
        let forwarder = tokio::spawn(async move {
            while let Some(event) = rx.recv().await {
                let _ = forward_app.emit(
                    EVENT_ASSISTANT,
                    TurnEvent {
                        turn_id: turn_for_events.clone(),
                        event,
                    },
                );
            }
        });

        let backend: Arc<dyn ToolBackend> = Arc::new(TauriBackend::new(
            cit,
            account_id.clone(),
            app_for_task.clone(),
            announcements,
            screen_context,
        ));
        assistant
            .run_turn(RunRequest {
                account_id,
                conversation_id,
                text,
                backend,
                tx,
                cancel,
            })
            .await;
        let _ = forwarder.await;

        // Release the active-turn slot.
        let app_state = app_for_task.state::<AppState>();
        let mut active = app_state
            .active_turn
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if active.as_ref().map(|t| t.id.as_str()) == Some(turn_for_cleanup.as_str()) {
            *active = None;
        }
    });

    Ok(())
}

#[tauri::command]
pub async fn assistant_cancel(state: State<'_, AppState>) -> Result<(), AppError> {
    ensure_unlocked(&state)?;
    let active = state.active_turn.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(turn) = active.as_ref() {
        turn.cancel.cancel();
    }
    Ok(())
}

// ----------------------------------------------------------- announcements

#[tauri::command]
pub async fn announcements_cached(
    state: State<'_, AppState>,
) -> Result<AnnouncementCache, AppError> {
    ensure_unlocked(&state)?;
    Ok(AnnouncementCache {
        items: state.announcements.cached()?,
        last_checked_at: state.announcements.last_checked_at()?,
    })
}

#[tauri::command]
pub async fn announcements_sync(
    state: State<'_, AppState>,
) -> Result<AnnouncementSyncResult, AppError> {
    ensure_unlocked(&state)?;
    let _guard = crate::state::announcements_lock().lock().await;
    Ok(state.announcements.sync().await?)
}

/// Open an announcement on the official college website in the default browser.
#[tauri::command]
pub async fn announcements_open(app: AppHandle, id: i64) -> Result<(), AppError> {
    if !(1..=1_000_000_000).contains(&id) {
        return Err(AppError::new("invalid_input", "رقم الإعلان غير صالح."));
    }
    let url = cit_core::parsers::announcement_url(id);
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|_| AppError::new("open_failed", "تعذّر فتح الرابط في المتصفح."))
}

// ------------------------------------------------------------------- study

fn cached_or_default(state: &AppState) -> Result<CachedData, AppError> {
    Ok(state.cit.startup_state()?.cached.unwrap_or_default())
}

fn absence_for(cached: &CachedData, threshold: f64) -> AbsenceReport {
    let empty = CoursesPage::default();
    let page = cached.courses.as_ref().unwrap_or(&empty);
    study::evaluate_absence(page, cached.dashboard.as_ref(), threshold)
}

#[tauri::command]
pub async fn study_settings_get(state: State<'_, AppState>) -> Result<StudySettings, AppError> {
    ensure_unlocked(&state)?;
    Ok(study::load_study_settings(&state.cit.store)?)
}

#[tauri::command]
pub async fn study_settings_set(
    state: State<'_, AppState>,
    settings: StudySettings,
) -> Result<StudySettings, AppError> {
    ensure_unlocked(&state)?;
    Ok(study::save_study_settings(&state.cit.store, &settings)?)
}

#[tauri::command]
pub async fn absence_report(state: State<'_, AppState>) -> Result<AbsenceReport, AppError> {
    ensure_unlocked(&state)?;
    let cached = cached_or_default(&state)?;
    let settings = study::load_study_settings(&state.cit.store)?;
    Ok(absence_for(&cached, settings.absence_threshold))
}

#[tauri::command]
pub async fn today_briefing(state: State<'_, AppState>) -> Result<TodayBriefing, AppError> {
    ensure_unlocked(&state)?;
    let cached = cached_or_default(&state)?;
    let settings = study::load_study_settings(&state.cit.store)?;
    let report = absence_for(&cached, settings.absence_threshold);
    Ok(study::today_briefing(
        chrono::Local::now().naive_local(),
        cached.timetable.as_ref(),
        cached.exams.as_ref(),
        Some(&report),
    ))
}

#[tauri::command]
pub async fn gpa_overview(state: State<'_, AppState>) -> Result<GpaOverview, AppError> {
    ensure_unlocked(&state)?;
    let cached = cached_or_default(&state)?;
    Ok(study::gpa_overview(
        cached.transcript.as_ref(),
        cached.courses.as_ref(),
    ))
}

#[tauri::command]
pub async fn gpa_simulate(
    state: State<'_, AppState>,
    selections: Vec<GpaSelection>,
) -> Result<GpaSimulation, AppError> {
    ensure_unlocked(&state)?;
    let cached = cached_or_default(&state)?;
    Ok(study::gpa_simulate(
        cached.transcript.as_ref(),
        cached.courses.as_ref(),
        &selections,
    )?)
}

#[tauri::command]
pub async fn calendar_export(
    app: AppHandle,
    state: State<'_, AppState>,
    kind: String,
) -> Result<CalendarExportResult, AppError> {
    ensure_unlocked(&state)?;
    export_calendar(&app, &state, kind.trim())
}

// --------------------------------------------------------------- reminders

#[tauri::command]
pub async fn reminders_settings_get(
    state: State<'_, AppState>,
) -> Result<RemindersSettings, AppError> {
    ensure_unlocked(&state)?;
    Ok(reminders::load_settings(&state.cit.store))
}

#[tauri::command]
pub async fn reminders_settings_set(
    app: AppHandle,
    state: State<'_, AppState>,
    settings: RemindersSettings,
) -> Result<RemindersSettings, AppError> {
    ensure_unlocked(&state)?;
    let previous = reminders::load_settings(&state.cit.store);
    let saved = reminders::save_settings(&state.cit.store, &settings)?;
    #[cfg(not(target_os = "android"))]
    {
        let autolaunch = app.autolaunch();
        if saved.autostart {
            if let Err(e) = autolaunch.enable() {
                // Keep persisted preferences consistent with OS state.
                let _ = reminders::save_settings(&state.cit.store, &previous);
                return Err(AppError::new(
                    "autostart_failed",
                    format!("تعذّر تفعيل بدء التشغيل التلقائي مع ويندوز: {e}"),
                ));
            }
        } else {
            // Removing a value that was never created is harmless; ignore errors.
            let _ = autolaunch.disable();
        }
    }
    #[cfg(target_os = "android")]
    {
        let _ = &app;
        if let Err(e) = cit_mobile::background_sync_set_enabled(saved.enabled) {
            // Keep persisted preferences consistent with native scheduling.
            let _ = reminders::save_settings(&state.cit.store, &previous);
            let _ = cit_mobile::background_sync_set_enabled(previous.enabled);
            return Err(AppError::new(
                "reminders_failed",
                format!("تعذّر تحديث جدولة التذكيرات: {e}"),
            ));
        }
        if saved.enabled && !previous.enabled {
            let _ = cit_mobile::background_sync_trigger_now();
        }
        crate::android_bg::refresh_schedule(state.inner());
    }
    Ok(saved)
}

#[tauri::command]
pub async fn reminder_test(app: AppHandle, state: State<'_, AppState>) -> Result<(), AppError> {
    ensure_unlocked(&state)?;
    #[cfg(not(target_os = "android"))]
    {
        reminders::send_test(&app);
    }
    #[cfg(target_os = "android")]
    {
        let _ = &app;
        cit_mobile::notify_now(
            9999,
            crate::schedule::CHANNEL_REMINDERS,
            "تطبيق الطالب — تجربة",
            "التنبيهات تعمل بنجاح. سنخبرك بالمحاضرات والامتحانات والإعلانات الجديدة.",
        )
        .map_err(|e| AppError::new("notify_failed", format!("تعذّر إظهار الإشعار: {e}")))?;
    }
    Ok(())
}

// ---------------------------------------------------------------- security

#[tauri::command]
pub async fn security_status(state: State<'_, AppState>) -> Result<SecurityStatus, AppError> {
    Ok(SecurityStatus {
        has_pin: security::has_pin(state.cit.secrets.as_ref())?,
        locked: state.is_locked(),
    })
}

/// Set or change the PIN. Changing an existing PIN requires `currentPin`.
#[tauri::command]
pub async fn security_set_pin(
    state: State<'_, AppState>,
    pin: String,
    current_pin: Option<String>,
) -> Result<SecurityStatus, AppError> {
    ensure_unlocked(&state)?;
    let secrets = state.cit.secrets.as_ref();
    if security::has_pin(secrets)? {
        let outcome = match current_pin.as_deref() {
            Some(current) => state
                .pin_throttle
                .verify(secrets, current, cit_core::now_unix())?,
            None => PinOutcome::Wrong {
                retry_after_secs: None,
            },
        };
        check_pin_outcome(outcome, "رمز القفل الحالي غير صحيح.")?;
    }
    security::set_pin(secrets, &pin)?;
    state.pin_throttle.reset();
    Ok(SecurityStatus {
        has_pin: true,
        locked: false,
    })
}

/// Disable the lock (requires the current PIN; there is no recovery).
#[tauri::command]
pub async fn security_clear_pin(
    state: State<'_, AppState>,
    pin: String,
) -> Result<SecurityStatus, AppError> {
    ensure_unlocked(&state)?;
    let secrets = state.cit.secrets.as_ref();
    let outcome = state
        .pin_throttle
        .verify(secrets, &pin, cit_core::now_unix())?;
    check_pin_outcome(outcome, "رمز القفل غير صحيح.")?;
    security::clear_pin(secrets)?;
    state.pin_throttle.reset();
    state.set_locked(false);
    Ok(SecurityStatus {
        has_pin: false,
        locked: false,
    })
}

fn verify_pin_inner(state: &AppState, pin: &str) -> Result<SecurityStatus, AppError> {
    let secrets = state.cit.secrets.as_ref();
    // If the app was locked only because the secret store could not be read
    // (fail-closed) and it now reports that no PIN is configured, recover
    // instead of trapping the user. A store error still propagates.
    if !security::has_pin(secrets)? {
        state.pin_throttle.reset();
        state.set_locked(false);
        return Ok(SecurityStatus {
            has_pin: false,
            locked: false,
        });
    }
    let outcome = state
        .pin_throttle
        .verify(secrets, pin, cit_core::now_unix())?;
    check_pin_outcome(outcome, "رمز القفل غير صحيح.")?;
    state.set_locked(false);
    Ok(SecurityStatus {
        has_pin: true,
        locked: false,
    })
}

#[tauri::command]
pub async fn security_verify_pin(
    state: State<'_, AppState>,
    pin: String,
) -> Result<SecurityStatus, AppError> {
    verify_pin_inner(&state, &pin)
}

#[tauri::command]
pub async fn security_lock(state: State<'_, AppState>) -> Result<SecurityStatus, AppError> {
    let has_pin = security::has_pin(state.cit.secrets.as_ref())?;
    if has_pin {
        // Cancel server-side too: the frontend cannot call assistant_cancel
        // after the lock command flips the gate.
        state.engage_lock();
    }
    Ok(SecurityStatus {
        has_pin,
        locked: has_pin,
    })
}

// ------------------------------------------------------------- android

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeInfo {
    pub platform: String,
    pub version: String,
}

#[tauri::command]
pub async fn runtime_info() -> Result<RuntimeInfo, AppError> {
    Ok(RuntimeInfo {
        platform: if cfg!(target_os = "android") {
            "android".to_string()
        } else {
            "windows".to_string()
        },
        version: env!("CARGO_PKG_VERSION").to_string(),
    })
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReminderPermissionResult {
    pub notifications: bool,
    pub exact_alarm: bool,
}

/// Requests notification + exact-alarm permissions on Android (called only
/// when the user turns reminders on). No-op on Windows.
#[tauri::command]
pub async fn android_request_reminder_permissions(
    app: AppHandle,
) -> Result<ReminderPermissionResult, AppError> {
    #[cfg(target_os = "android")]
    {
        use cit_mobile::CitMobileExt;
        let notif: serde_json::Value = app
            .cit_mobile()
            .run_async("requestNotificationPermission", serde_json::json!({}))
            .await
            .map_err(|e| {
                AppError::new("permission_failed", format!("تعذّر طلب إذن الإشعارات: {e}"))
            })?;
        let notifications = notif
            .get("granted")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let exact: serde_json::Value = app
            .cit_mobile()
            .run_async("requestExactAlarmPermission", serde_json::json!({}))
            .await
            .unwrap_or_else(|_| serde_json::json!({ "exact": true }));
        let exact_alarm = exact.get("exact").and_then(|v| v.as_bool()).unwrap_or(true);
        Ok(ReminderPermissionResult {
            notifications,
            exact_alarm,
        })
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = app;
        Ok(ReminderPermissionResult {
            notifications: true,
            exact_alarm: true,
        })
    }
}

/// Moves the Android task to the background from the root screen (back button).
#[tauri::command]
pub async fn android_exit_app(app: AppHandle) -> Result<(), AppError> {
    #[cfg(target_os = "android")]
    {
        use cit_mobile::CitMobileExt;
        app.cit_mobile()
            .run_async::<serde_json::Value>("exitApp", serde_json::json!({}))
            .await
            .map_err(|e| AppError::new("exit_failed", format!("تعذّر إغلاق التطبيق: {e}")))?;
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = app;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use cit_ai::AssistantService;
    use cit_core::announcements::AnnouncementService;
    use cit_core::secrets::MemorySecretStore;
    use cit_core::store::Store;
    use cit_core::CitService;
    use std::sync::atomic::AtomicBool;
    use std::sync::{Arc, Mutex};

    fn test_state(secrets: Arc<dyn cit_core::secrets::SecretStore>, locked: bool) -> AppState {
        let store = Arc::new(Store::open_in_memory().unwrap());
        let announcements = Arc::new(AnnouncementService::new(store.clone()).unwrap());
        AppState {
            cit: Arc::new(CitService::new(store.clone(), secrets.clone())),
            assistant: Arc::new(AssistantService::new(store, secrets)),
            announcements,
            locked: AtomicBool::new(locked),
            pin_throttle: crate::security::PinThrottle::new(),
            active_turn: Mutex::new(None),
            print_ready: Mutex::new(None),
        }
    }

    struct FailingSecretStore;

    impl cit_core::secrets::SecretStore for FailingSecretStore {
        fn get(&self, _key: &str) -> Result<Option<String>, cit_core::CoreError> {
            Err(cit_core::CoreError::secret("backend unavailable"))
        }
        fn set(&self, _key: &str, _value: &str) -> Result<(), cit_core::CoreError> {
            Err(cit_core::CoreError::secret("backend unavailable"))
        }
        fn delete(&self, _key: &str) -> Result<(), cit_core::CoreError> {
            Err(cit_core::CoreError::secret("backend unavailable"))
        }
    }

    #[test]
    fn locked_state_blocks_data_and_assistant_commands() {
        let secrets: Arc<dyn cit_core::secrets::SecretStore> = Arc::new(MemorySecretStore::new());
        let state = test_state(secrets, true);
        let err = ensure_unlocked(&state).unwrap_err();
        assert_eq!(err.code, "locked");
        state.set_locked(false);
        assert!(ensure_unlocked(&state).is_ok());
    }

    #[test]
    fn engaging_lock_cancels_active_assistant_turn() {
        let secrets: Arc<dyn cit_core::secrets::SecretStore> = Arc::new(MemorySecretStore::new());
        let state = test_state(secrets, false);
        let cancel = tokio_util::sync::CancellationToken::new();
        *state.active_turn.lock().unwrap() = Some(crate::state::ActiveTurn {
            id: "turn-1".into(),
            cancel: cancel.clone(),
        });
        assert!(!cancel.is_cancelled());
        state.engage_lock();
        assert!(state.is_locked());
        assert!(cancel.is_cancelled());
    }

    #[test]
    fn pin_outcomes_map_to_invalid_or_throttled_errors() {
        assert!(check_pin_outcome(PinOutcome::Correct, "wrong").is_ok());

        let err = check_pin_outcome(
            PinOutcome::Wrong {
                retry_after_secs: None,
            },
            "wrong",
        )
        .unwrap_err();
        assert_eq!(err.code, "invalid_pin");
        assert_eq!(err.retry_after_secs, None);

        let err = check_pin_outcome(
            PinOutcome::Wrong {
                retry_after_secs: Some(4),
            },
            "wrong",
        )
        .unwrap_err();
        assert_eq!(err.code, "pin_throttled");
        assert_eq!(err.retry_after_secs, Some(4));

        let err = check_pin_outcome(
            PinOutcome::Throttled {
                retry_after_secs: 7,
            },
            "wrong",
        )
        .unwrap_err();
        assert_eq!(err.code, "pin_throttled");
        assert_eq!(err.retry_after_secs, Some(7));
    }

    #[test]
    fn pin_verification_fails_closed_and_recovers_when_no_pin_exists() {
        // No PIN configured and a stale fail-closed lock: an unlock attempt
        // reports no PIN and clears the lock instead of trapping the user.
        let secrets: Arc<dyn cit_core::secrets::SecretStore> = Arc::new(MemorySecretStore::new());
        let state = test_state(secrets, true);
        let status = verify_pin_inner(&state, "1234").unwrap();
        assert!(!status.has_pin);
        assert!(!status.locked);
        assert!(!state.is_locked());

        // Secret-store failure keeps the app locked and is not counted as a
        // wrong PIN attempt.
        let failing = test_state(Arc::new(FailingSecretStore), true);
        let err = verify_pin_inner(&failing, "1234").unwrap_err();
        assert_eq!(err.code, cit_core::CoreError::secret("x").code());
        assert!(failing.is_locked());
        assert_eq!(failing.pin_throttle.retry_after(cit_core::now_unix()), None);

        // A real PIN stays locked on wrong input and throttles after repeated
        // failures.
        let secrets = Arc::new(MemorySecretStore::new());
        crate::security::set_pin(secrets.as_ref(), "1234").unwrap();
        let state = test_state(secrets, true);
        for _ in 0..crate::security::PIN_THROTTLE_FREE_ATTEMPTS {
            let err = verify_pin_inner(&state, "0000").unwrap_err();
            assert_eq!(err.code, "invalid_pin");
            assert!(state.is_locked());
        }
        let err = verify_pin_inner(&state, "0000").unwrap_err();
        assert_eq!(err.code, "pin_throttled");
        assert!(err.retry_after_secs.unwrap() > 0);
        assert!(state.is_locked());
        // While throttled even the correct PIN is refused.
        let err = verify_pin_inner(&state, "1234").unwrap_err();
        assert_eq!(err.code, "pin_throttled");
        assert!(state.is_locked());
    }

    #[test]
    fn assistant_state_handles_fresh_install_without_provider() {
        let secrets: Arc<dyn cit_core::secrets::SecretStore> = Arc::new(MemorySecretStore::new());
        let state = test_state(secrets, false);
        assert!(!assistant_has_key_for_settings(&state).unwrap());
    }

    #[test]
    fn account_ids_are_validated() {
        assert!(valid_account_id("acc_6f15865543768bc1"));
        assert!(!valid_account_id("acc_"));
        assert!(!valid_account_id("acc_6f15865543768bc"));
        assert!(!valid_account_id("acc_6f15865543768bcz"));
        assert!(!valid_account_id("../acc_6f15865543768bc1"));
    }

    #[test]
    fn api_keys_are_single_line_and_bounded() {
        assert_eq!(validate_api_key("  sk-test-123  ").unwrap(), "sk-test-123");
        assert!(validate_api_key("   ").is_err());
        assert!(validate_api_key("sk-test\nsecond-line").is_err());
        assert!(validate_api_key("sk test").is_err());
        assert!(validate_api_key(&"k".repeat(MAX_API_KEY_BYTES + 1)).is_err());
        assert_eq!(validate_optional_api_key(None).unwrap(), None);
        assert_eq!(validate_optional_api_key(Some("  ")).unwrap(), None);
        assert_eq!(
            validate_optional_api_key(Some("  sk-test  ")).unwrap(),
            Some("sk-test")
        );
        assert!(validate_optional_api_key(Some("sk test")).is_err());
    }
}
