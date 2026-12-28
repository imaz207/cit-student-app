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
        if settings.provider_id.trim().is_empty() {
            settings.provider_id = crate::settings::DEFAULT_PROVIDER_ID.to_string();
        }
        // Upgrade rows saved before the preset shipped defaults: fill a missing
        // base URL / model from the selected provider preset.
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

    fn sanitize(settings: &mut AiSettings) {
        settings.provider_id = settings.provider_id.trim().to_string();
        if settings.provider_id.is_empty() {
            settings.provider_id = crate::settings::DEFAULT_PROVIDER_ID.to_string();
        }
        let raw_url = settings.base_url.trim();
        settings.base_url = if raw_url.ends_with("://") {
            raw_url.to_string()
        } else {
            raw_url.trim_end_matches('/').to_string()
        };
        settings.model = settings.model.trim().to_string();
        settings.custom_instructions = settings
            .custom_instructions
            .trim()
            .chars()
            .take(2000)
            .collect();
        let mut models: Vec<String> = settings
            .models
            .iter()
            .map(|m| m.trim().to_string())
            .filter(|m| !m.is_empty())
            .collect();
        models.sort();
        models.dedup();
        models.truncate(500);
        settings.models = models;
    }

    pub fn save_settings(&self, settings: &AiSettings) -> Result<AiSettings, AiError> {
        let mut clean = settings.clone();
        Self::sanitize(&mut clean);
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
        Ok(self.secrets.get(&ai_key_secret_key(provider_id))?)
    }

    pub fn has_api_key(&self, provider_id: &str) -> Result<bool, AiError> {
        Ok(self
            .api_key(provider_id)?
            .map(|k| !k.trim().is_empty())
            .unwrap_or(false))
    }

    /// Save (or clear, when `api_key` is blank) the API key for a provider.
    pub fn save_api_key(&self, provider_id: &str, api_key: &str) -> Result<(), AiError> {
        let key = ai_key_secret_key(provider_id);
        let trimmed = api_key.trim();
        if trimmed.is_empty() {
            self.secrets.delete(&key)?;
        } else {
            self.secrets.set(&key, trimmed)?;
        }
        Ok(())
    }

    pub fn delete_api_key(&self, provider_id: &str) -> Result<(), AiError> {
        self.secrets.delete(&ai_key_secret_key(provider_id))?;
        Ok(())
    }

    fn resolve_key(
        &self,
        settings: &AiSettings,
        key_override: Option<&str>,
    ) -> Result<String, AiError> {
        if let Some(k) = key_override.map(str::trim).filter(|k| !k.is_empty()) {
            return Ok(k.to_string());
        }
        match self.api_key(&settings.provider_id)? {
            Some(k) if !k.trim().is_empty() => Ok(k),
            _ => Err(AiError::NotConfigured),
        }
    }

    /// Build a provider client from settings + (optional) key override.
    pub fn client(
        &self,
        settings: &AiSettings,
        key_override: Option<&str>,
    ) -> Result<AiClient, AiError> {
        let key = self.resolve_key(settings, key_override)?;
        AiClient::new(&settings.base_url, &key)
    }

    /// Verify the base URL + API key (and optionally the model). Caches the
    /// model list and auto-selects the first model when none is set.
    pub async fn test_connection(
        &self,
        settings: &AiSettings,
        key_override: Option<&str>,
    ) -> Result<ConnectionCheck, AiError> {
        if settings.base_url.trim().is_empty() {
            return Err(AiError::InvalidConfig(
                "أدخل عنوان خدمة المزوّد (Base URL).".into(),
            ));
        }
        let client = self.client(settings, key_override)?;
        let check = client.check(&settings.model).await?;
        if check.ok {
            let mut saved = settings.clone();
            if !check.models.is_empty() {
                saved.models = check.models.clone();
            }
            if saved.model.trim().is_empty() && !saved.models.is_empty() {
                saved.model = saved.models[0].clone();
            }
            if saved.provider_id.trim().is_empty() {
                saved.provider_id = crate::settings::DEFAULT_PROVIDER_ID.to_string();
            }
            let _ = self.save_settings(&saved);
        }
        Ok(check)
    }

    /// Fetch the provider's model list and cache it in settings.
    pub async fn list_models(
        &self,
        settings: &AiSettings,
        key_override: Option<&str>,
    ) -> Result<Vec<String>, AiError> {
        let client = self.client(settings, key_override)?;
        let models = client.list_models().await?;
        let mut saved = settings.clone();
        saved.models = models.clone();
        let _ = self.save_settings(&saved);
        Ok(models)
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
        Ok(self.store.create_conversation(account_id, title)?)
    }

    pub fn rename_conversation(&self, id: &str, title: &str) -> Result<(), AiError> {
        Ok(self.store.rename_conversation(id, title)?)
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
        let text = req.text.trim();
        if text.is_empty() {
            let _ = tx.send(error_event(&AiError::InvalidConfig(
                "اكتب رسالتك أولاً.".into(),
            )));
            return;
        }

        let settings = self.settings();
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
                .create_conversation(&req.account_id, &title_for(text))
            {
                Ok(conv) => (conv, true),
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
