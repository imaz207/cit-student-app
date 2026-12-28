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
use cit_core::service::CachedData;
use cit_core::store::{AccountRecord, ChatMessage, Conversation};
use cit_core::sync::{SyncEvent, SyncReport};

use crate::backend::TauriBackend;
use crate::error::AppError;
use crate::state::{ActiveTurn, AppState, EVENT_ASSISTANT, EVENT_SYNC};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BootstrapInfo {
    pub account_id: Option<String>,
    pub cached: Option<CachedData>,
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

/// API keys are single-line tokens; reject whitespace/control characters and
/// absurd lengths before they reach the OS secret store.
fn validate_api_key(raw: &str) -> Result<&str, AppError> {
    let key = raw.trim();
    if key.is_empty() {
        return Ok(key);
    }
    if key.len() > MAX_API_KEY_BYTES || key.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err(AppError::new(
            "invalid_input",
            "مفتاح API غير صالح. الصق المفتاح كما هو دون مسافات أو أسطر إضافية.",
        ));
    }
    Ok(key)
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
    let startup = state.cit.startup_state()?;
    Ok(BootstrapInfo {
        account_id: startup.account_id,
        cached: startup.cached,
    })
}

#[tauri::command]
pub async fn get_cached(state: State<'_, AppState>) -> Result<CachedData, AppError> {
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
    let _guard = state.sync_lock.lock().await;
    let emitter = app.clone();
    let progress = move |ev: SyncEvent| {
        let _ = emitter.emit(EVENT_SYNC, &ev);
    };
    let report = state.cit.sign_in(sid, &password, Some(&progress)).await?;
    let startup = state.cit.startup_state()?;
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
    if !valid_account_id(&account_id) {
        return Err(AppError::new("invalid_input", "معرّف الحساب غير صالح."));
    }
    let _guard = state.sync_lock.lock().await;
    let emitter = app.clone();
    let progress = move |ev: SyncEvent| {
        let _ = emitter.emit(EVENT_SYNC, &ev);
    };
    let report = state
        .cit
        .sign_in_saved(&account_id, Some(&progress))
        .await?;
    let startup = state.cit.startup_state()?;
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
    let _guard = state.sync_lock.lock().await;
    let emitter = app.clone();
    let progress = move |ev: SyncEvent| {
        let _ = emitter.emit(EVENT_SYNC, &ev);
    };
    Ok(state.cit.sync_last(Some(&progress)).await?)
}

#[tauri::command]
pub async fn logout(state: State<'_, AppState>) -> Result<(), AppError> {
    state.cit.sign_out().await?;
    Ok(())
}

#[tauri::command]
pub async fn list_accounts(state: State<'_, AppState>) -> Result<Vec<AccountRecord>, AppError> {
    Ok(state.cit.store.list_accounts()?)
}

#[tauri::command]
pub async fn forget_account(
    state: State<'_, AppState>,
    account_id: String,
) -> Result<(), AppError> {
    if !valid_account_id(&account_id) {
        return Err(AppError::new("invalid_input", "معرّف الحساب غير صالح."));
    }
    state.cit.forget_account(&account_id)?;
    Ok(())
}

// ---------------------------------------------------------------- assistant

#[tauri::command]
pub async fn assistant_state(state: State<'_, AppState>) -> Result<AssistantStateInfo, AppError> {
    let settings = state.assistant.settings();
    let has_api_key = state.assistant.has_api_key(&settings.provider_id)?;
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
    Ok(state.assistant.save_settings(&settings)?)
}

#[tauri::command]
pub async fn assistant_save_api_key(
    state: State<'_, AppState>,
    provider_id: String,
    api_key: String,
) -> Result<bool, AppError> {
    let key = validate_api_key(&api_key)?;
    state.assistant.save_api_key(&provider_id, key)?;
    Ok(state.assistant.has_api_key(&provider_id)?)
}

#[tauri::command]
pub async fn assistant_delete_api_key(
    state: State<'_, AppState>,
    provider_id: String,
) -> Result<bool, AppError> {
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
    Ok(state.assistant.has_api_key(&provider_id)?)
}

#[tauri::command]
pub async fn assistant_test_connection(
    state: State<'_, AppState>,
    settings: AiSettings,
    api_key: Option<String>,
) -> Result<ConnectionCheck, AppError> {
    let key = api_key.as_deref().map(str::trim).filter(|k| !k.is_empty());
    Ok(state.assistant.test_connection(&settings, key).await?)
}

#[tauri::command]
pub async fn assistant_list_models(
    state: State<'_, AppState>,
    settings: AiSettings,
    api_key: Option<String>,
) -> Result<Vec<String>, AppError> {
    let key = api_key.as_deref().map(str::trim).filter(|k| !k.is_empty());
    Ok(state.assistant.list_models(&settings, key).await?)
}

#[tauri::command]
pub async fn assistant_list_conversations(
    state: State<'_, AppState>,
) -> Result<Vec<Conversation>, AppError> {
    let account_id = current_account(&state)?;
    Ok(state.assistant.list_conversations(&account_id)?)
}

#[tauri::command]
pub async fn assistant_conversation_messages(
    state: State<'_, AppState>,
    conversation_id: String,
) -> Result<Vec<ChatMessage>, AppError> {
    ensure_owned_conversation(&state, &conversation_id)?;
    Ok(state.assistant.messages(&conversation_id)?)
}

#[tauri::command]
pub async fn assistant_rename_conversation(
    state: State<'_, AppState>,
    conversation_id: String,
    title: String,
) -> Result<(), AppError> {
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
    let account_id = current_account(&state)?;
    state
        .assistant
        .delete_conversation(&account_id, &conversation_id)?;
    Ok(())
}

#[tauri::command]
pub async fn assistant_active_turn(state: State<'_, AppState>) -> Result<Option<String>, AppError> {
    let active = state.active_turn.lock().unwrap_or_else(|e| e.into_inner());
    Ok(active.as_ref().map(|t| t.id.clone()))
}

#[tauri::command]
pub async fn assistant_send(
    app: AppHandle,
    state: State<'_, AppState>,
    conversation_id: Option<String>,
    text: String,
) -> Result<(), AppError> {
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
    let sync_lock = state.sync_lock.clone();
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
            sync_lock,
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
    let active = state.active_turn.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(turn) = active.as_ref() {
        turn.cancel.cancel();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert_eq!(validate_api_key("   ").unwrap(), "");
        assert!(validate_api_key("sk-test\nsecond-line").is_err());
        assert!(validate_api_key("sk test").is_err());
        assert!(validate_api_key(&"k".repeat(MAX_API_KEY_BYTES + 1)).is_err());
    }
}
