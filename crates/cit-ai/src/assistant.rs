//! High-level assistant service used by the desktop app and the CLI.
//!
//! It owns assistant settings (in SQLite), the API key (in the OS secret
//! store), conversations/messages (in SQLite) and runs chat turns through the
//! agent loop.

use std::sync::Arc;

use tokio::sync::mpsc::UnboundedSender;
use tokio_util::sync::CancellationToken;

use cit_core::secrets::{ai_key_secret_key, SecretStore};
use cit_core::store::{ChatMessage, Conversation, Store};

use crate::agent::execute_turn;
use crate::context::title_for;
use crate::error::AiError;
use crate::events::{error_event, AiEvent};
use crate::provider::{normalize_base_url, AiClient, ConnectionCheck};
use crate::settings::{AiSettings, PRESETS, SETTINGS_KEY};
use crate::tools::ToolBackend;

/// Max characters accepted for one user message.
pub const MAX_USER_MESSAGE_CHARS: usize = 8_000;
/// Max characters kept for a conversation title.
pub const MAX_CONVERSATION_TITLE_CHARS: usize = 120;
const MAX_PROVIDER_ID_CHARS: usize = 64;
const MAX_MODEL_ID_CHARS: usize = 200;
const MAX_MODELS_COUNT: usize = 500;
const MAX_CUSTOM_INSTRUCTIONS_CHARS: usize = 2000;
const MAX_API_KEY_BYTES: usize = 4096;

/// Validate a provider id instead of silently rewriting it. Trims surrounding
/// whitespace but rejects empty, overlong or unsafe ids.
fn validate_provider_id(raw: &str) -> Result<String, AiError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(AiError::InvalidConfig("اختر مزوّد المساعد أولاً.".into()));
    }
    if trimmed.chars().count() > MAX_PROVIDER_ID_CHARS
        || !trimmed
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | ':'))
    {
        return Err(AiError::InvalidConfig("معرّف المزوّد غير صالح.".into()));
    }
    Ok(trimmed.to_string())
}

fn provider_id_for_key(raw: &str) -> Result<String, AiError> {
    validate_provider_id(raw)
}

/// Validate a model id: no control characters or whitespace, bounded length.
fn validate_model_id(raw: &str) -> Result<String, AiError> {
    let model = raw.trim();
    if model.is_empty() {
        return Err(AiError::InvalidConfig("اختر أو أدخل اسم الموديل.".into()));
    }
    if model.chars().count() > MAX_MODEL_ID_CHARS
        || model.chars().any(|c| c.is_control() || c.is_whitespace())
    {
        return Err(AiError::InvalidConfig("اسم الموديل غير صالح.".into()));
    }
    Ok(model.to_string())
}

/// Validate a non-empty API key for use with a provider request.
fn validate_api_key_value(raw: &str) -> Result<String, AiError> {
    let key = raw.trim();
    if key.is_empty() {
        return Err(AiError::InvalidConfig("أدخل مفتاح API أولاً.".into()));
    }
    if key.len() > MAX_API_KEY_BYTES || key.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err(AiError::InvalidConfig(
            "مفتاح API غير صالح. الصق المفتاح كما هو دون مسافات أو أسطر إضافية.".into(),
        ));
    }
    Ok(key.to_string())
}

fn clean_title(raw: &str, fallback: &str) -> String {
    let flat: String = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    let out: String = flat.chars().take(MAX_CONVERSATION_TITLE_CHARS).collect();
    if out.is_empty() {
        fallback.to_string()
    } else {
        out
    }
}

/// Parameters for one assistant turn.
pub struct RunRequest {
    pub account_id: String,
    /// `None` creates a new conversation.
    pub conversation_id: Option<String>,
    pub text: String,
    pub backend: Arc<dyn ToolBackend>,
    pub tx: UnboundedSender<AiEvent>,
    pub cancel: CancellationToken,
}

pub struct AssistantService {
    store: Arc<Store>,
    secrets: Arc<dyn SecretStore>,
}

impl AssistantService {
    pub fn new(store: Arc<Store>, secrets: Arc<dyn SecretStore>) -> Self {
        Self { store, secrets }
    }

    pub fn store(&self) -> &Arc<Store> {
        &self.store
    }

    pub fn secrets(&self) -> &Arc<dyn SecretStore> {
        &self.secrets
    }

    // ----------------------------------------------------------- settings

    /// Load assistant settings (defaults when nothing was saved yet).
    pub fn settings(&self) -> AiSettings {
        let mut settings: AiSettings = self
            .store
            .get_setting_json(SETTINGS_KEY)
            .ok()
            .flatten()
            .unwrap_or_default();
        // Upgrade rows saved before the preset shipped defaults: fill a missing
        // base URL / model from the selected provider preset. A fresh install
        // has no provider yet, so it stays empty until the user chooses one.
        if let Some(preset) = crate::settings::preset(settings.provider_id.trim()) {
            let base = settings.base_url.trim().trim_end_matches('/');
            // Token Harbor's OpenAI-compatible API lives under /v1; the bare
            // site URL serves the HTML catalog instead of JSON, so heal it.
            let bare_token_harbor = preset.id == "token-harbor"
                && matches!(
                    base,
                    "https://tokenharbor.ai" | "https://www.tokenharbor.ai"
                );
            if !preset.default_base_url.is_empty()
                && (bare_token_harbor || settings.base_url.trim().is_empty())
            {
                settings.base_url = preset.default_base_url.to_string();
            }
            if settings.model.trim().is_empty() && !preset.default_model.is_empty() {
                settings.model = preset.default_model.to_string();
            }
        }
        settings
    }

    pub fn save_settings(&self, settings: &AiSettings) -> Result<AiSettings, AiError> {
        let mut clean = settings.clone();
        clean.provider_id = validate_provider_id(&settings.provider_id)?;

        let raw_url = settings.base_url.trim();
        let url = if raw_url.is_empty() {
            crate::settings::preset(&clean.provider_id)
                .map(|p| p.default_base_url)
                .filter(|u| !u.trim().is_empty())
                .map(str::to_string)
                .ok_or_else(|| {
                    AiError::InvalidConfig("أدخل عنوان خدمة المزوّد (Base URL).".into())
                })?
        } else {
            raw_url.to_string()
        };
        clean.base_url = normalize_base_url(&url)?;

        let raw_model = settings.model.trim();
        let model = if raw_model.is_empty() {
            crate::settings::preset(&clean.provider_id)
                .map(|p| p.default_model)
                .filter(|m| !m.trim().is_empty())
                .map(str::to_string)
                .ok_or_else(|| AiError::InvalidConfig("اختر أو أدخل اسم الموديل.".into()))?
        } else {
            raw_model.to_string()
        };
        clean.model = validate_model_id(&model)?;

        // Long free-form instructions and cached model lists are bounded
        // rather than rejected.
        clean.custom_instructions = settings
            .custom_instructions
            .trim()
            .chars()
            .take(MAX_CUSTOM_INSTRUCTIONS_CHARS)
            .collect();
        let mut models = Vec::new();
        for model in &settings.models {
            let trimmed = model.trim();
            if trimmed.is_empty()
                || trimmed.chars().count() > MAX_MODEL_ID_CHARS
                || trimmed.chars().any(|c| c.is_control() || c.is_whitespace())
            {
                continue;
            }
            models.push(trimmed.to_string());
        }
        models.sort();
        models.dedup();
        models.truncate(MAX_MODELS_COUNT);
        clean.models = models;

        self.store
            .set_setting_json(SETTINGS_KEY, &clean)
            .map_err(AiError::from)?;
        Ok(clean)
    }

    /// Built-in provider presets for the settings screen.
    pub fn presets() -> &'static [crate::settings::ProviderPreset] {
        PRESETS
    }

    // ----------------------------------------------------------- API keys

    /// Read the API key for a provider. **Never expose this to the UI.**
    pub fn api_key(&self, provider_id: &str) -> Result<Option<String>, AiError> {
        let id = provider_id_for_key(provider_id)?;
        Ok(self.secrets.get(&ai_key_secret_key(&id))?)
    }

    pub fn has_api_key(&self, provider_id: &str) -> Result<bool, AiError> {
        Ok(self
            .api_key(provider_id)?
            .map(|k| !k.trim().is_empty())
            .unwrap_or(false))
    }

    /// Save (or clear, when `api_key` is blank) the API key for a provider.
    pub fn save_api_key(&self, provider_id: &str, api_key: &str) -> Result<(), AiError> {
        let id = provider_id_for_key(provider_id)?;
        let key = ai_key_secret_key(&id);
        let trimmed = api_key.trim();
        if trimmed.is_empty() {
            self.secrets.delete(&key)?;
        } else {
            let valid = validate_api_key_value(trimmed)?;
            self.secrets.set(&key, &valid)?;
        }
        Ok(())
    }

    pub fn delete_api_key(&self, provider_id: &str) -> Result<(), AiError> {
        let id = provider_id_for_key(provider_id)?;
        self.secrets.delete(&ai_key_secret_key(&id))?;
        Ok(())
    }

    fn resolve_key(
        &self,
        provider_id: &str,
        key_override: Option<&str>,
    ) -> Result<String, AiError> {
        if let Some(k) = key_override.map(str::trim).filter(|k| !k.is_empty()) {
            return validate_api_key_value(k);
        }
        match self.api_key(provider_id)? {
            Some(k) if !k.trim().is_empty() => validate_api_key_value(&k),
            _ => Err(AiError::NotConfigured),
        }
    }

    /// Build a provider client from settings + (optional) key override.
    /// Validates the provider id, base URL and API key before any request.
    pub fn client(
        &self,
        settings: &AiSettings,
        key_override: Option<&str>,
    ) -> Result<AiClient, AiError> {
        let provider_id = validate_provider_id(&settings.provider_id)?;
        let base_url = normalize_base_url(&settings.base_url)?;
        let key = self.resolve_key(&provider_id, key_override)?;
        AiClient::new(&base_url, &key)
    }

    /// Verify the base URL + API key (and optionally the model). Never
    /// persists settings or fetched models: only explicit saves mutate stored
    /// settings.
    pub async fn test_connection(
        &self,
        settings: &AiSettings,
        key_override: Option<&str>,
    ) -> Result<ConnectionCheck, AiError> {
        let provider_id = validate_provider_id(&settings.provider_id)?;
        let base_url = normalize_base_url(&settings.base_url)?;
        let model = if settings.model.trim().is_empty() {
            String::new()
        } else {
            validate_model_id(&settings.model)?
        };
        let mut effective = settings.clone();
        effective.provider_id = provider_id;
        effective.base_url = base_url;
        effective.model = model;
        let client = self.client(&effective, key_override)?;
        client.check(&effective.model).await
    }

    /// Fetch the provider's model list. Never persists the returned list or
    /// settings; the UI updates its draft and the user saves explicitly.
    pub async fn list_models(
        &self,
        settings: &AiSettings,
        key_override: Option<&str>,
    ) -> Result<Vec<String>, AiError> {
        let provider_id = validate_provider_id(&settings.provider_id)?;
        let base_url = normalize_base_url(&settings.base_url)?;
        let mut effective = settings.clone();
        effective.provider_id = provider_id;
        effective.base_url = base_url;
        let client = self.client(&effective, key_override)?;
        client.list_models().await
    }

    /// Convert a relative or absolute base URL into a canonical form for
    /// display; returns the error message for invalid input.
    pub fn validate_base_url(raw: &str) -> Result<String, AiError> {
        normalize_base_url(raw)
    }

    // ------------------------------------------------------ conversations

    pub fn list_conversations(&self, account_id: &str) -> Result<Vec<Conversation>, AiError> {
        Ok(self.store.list_conversations(account_id)?)
    }

    pub fn create_conversation(
        &self,
        account_id: &str,
        title: &str,
    ) -> Result<Conversation, AiError> {
        let title = clean_title(title, "محادثة جديدة");
        Ok(self.store.create_conversation(account_id, &title)?)
    }

    pub fn rename_conversation(&self, id: &str, title: &str) -> Result<(), AiError> {
        let flat: String = title.split_whitespace().collect::<Vec<_>>().join(" ");
        if flat.is_empty() {
            // Blank titles are ignored (same as the store layer).
            return Ok(());
        }
        let title = clean_title(&flat, "محادثة جديدة");
        Ok(self.store.rename_conversation(id, &title)?)
    }

    pub fn delete_conversation(&self, account_id: &str, id: &str) -> Result<(), AiError> {
        // Only delete conversations owned by the given account.
        match self.store.get_conversation(id)? {
            Some(conv) if conv.account_id == account_id => {
                self.store.delete_conversation(id)?;
                Ok(())
            }
            _ => Ok(()),
        }
    }

    pub fn messages(&self, conversation_id: &str) -> Result<Vec<ChatMessage>, AiError> {
        Ok(self.store.list_chat_messages(conversation_id)?)
    }

    // ------------------------------------------------------------ turn

    /// Run one user message. Emits streaming events on `req.tx` and always
    /// finishes with a terminal event (`Done`, `Cancelled` or `Error`).
    pub async fn run_turn(&self, req: RunRequest) {
        let tx = &req.tx;
        if req.cancel.is_cancelled() {
            let _ = tx.send(AiEvent::Cancelled {
                conversation_id: req.conversation_id.clone().unwrap_or_default(),
                message_id: None,
                partial: String::new(),
            });
            return;
        }
        let text = req.text.trim();
        if text.is_empty() {
            let _ = tx.send(error_event(&AiError::InvalidConfig(
                "اكتب رسالتك أولاً.".into(),
            )));
            return;
        }
        if text.chars().count() > MAX_USER_MESSAGE_CHARS {
            let _ = tx.send(error_event(&AiError::InvalidConfig(format!(
                "الرسالة طويلة جداً. اختصرها إلى {MAX_USER_MESSAGE_CHARS} حرف كحد أقصى."
            ))));
            return;
        }

        let settings = self.settings();
        if settings.provider_id.trim().is_empty() {
            let _ = tx.send(error_event(&AiError::InvalidConfig(
                "اختر مزوّد المساعد من الإعدادات أولاً.".into(),
            )));
            return;
        }
        if validate_provider_id(&settings.provider_id).is_err() {
            let _ = tx.send(error_event(&AiError::InvalidConfig(
                "معرّف المزوّد غير صالح.".into(),
            )));
            return;
        }
        if settings.base_url.trim().is_empty() {
            let _ = tx.send(error_event(&AiError::InvalidConfig(
                "أدخل عنوان خدمة المزوّد (Base URL) في إعدادات المساعد.".into(),
            )));
            return;
        }
        if settings.model.trim().is_empty() {
            let _ = tx.send(error_event(&AiError::InvalidConfig(
                "اختر أو أدخل اسم الموديل في إعدادات المساعد.".into(),
            )));
            return;
        }
        if validate_model_id(&settings.model).is_err() {
            let _ = tx.send(error_event(&AiError::InvalidConfig(
                "اسم الموديل غير صالح.".into(),
            )));
            return;
        }
        let client = match self.client(&settings, None) {
            Ok(c) => c,
            Err(e) => {
                let _ = tx.send(error_event(&e));
                return;
            }
        };

        // Resolve or create the conversation.
        let conversation = match req
            .conversation_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            Some(id) => match self.store.get_conversation(id) {
                Ok(Some(conv)) if conv.account_id == req.account_id => (conv, false),
                Ok(Some(_)) => {
                    let _ = tx.send(error_event(&AiError::InvalidConfig(
                        "هذه المحادثة لا تنتمي إلى الحساب الحالي.".into(),
                    )));
                    return;
                }
                Ok(None) => {
                    let _ = tx.send(error_event(&AiError::InvalidConfig(
                        "المحادثة المطلوبة غير موجودة.".into(),
                    )));
                    return;
                }
                Err(e) => {
                    let _ = tx.send(error_event(&AiError::from(e)));
                    return;
                }
            },
            None => match self
                .store
                .create_conversation_for_existing_account(&req.account_id, &title_for(text))
            {
                Ok(Some(conv)) => (conv, true),
                Ok(None) => {
                    let _ = tx.send(error_event(&AiError::InvalidConfig(
                        "الحساب غير موجود أو تم حذفه من هذا الجهاز.".into(),
                    )));
                    return;
                }
                Err(e) => {
                    let _ = tx.send(error_event(&AiError::from(e)));
                    return;
                }
            },
        };
        let (conv, created) = conversation;
        if created {
            let _ = tx.send(AiEvent::ConversationCreated {
                conversation_id: conv.id.clone(),
                title: conv.title.clone(),
            });
        }
        if let Err(e) = self
            .store
            .add_chat_message(&conv.id, "user", text, None, None, None)
        {
            let _ = tx.send(error_event(&AiError::from(e)));
            return;
        }

        execute_turn(
            &self.store,
            &settings,
            &client,
            req.backend,
            &conv.id,
            tx,
            &req.cancel,
        )
        .await;
    }
}
