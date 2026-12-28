use serde::{Deserialize, Serialize};

/// Key used in the `settings` table of SQLite.
pub const SETTINGS_KEY: &str = "ai.settings";
/// Default provider preset id.
pub const DEFAULT_PROVIDER_ID: &str = "token-harbor";

/// How tool calling is used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum ToolMode {
    /// Use tools when the model supports them; fall back to context-only mode
    /// automatically when the provider rejects tools.
    #[default]
    Auto,
    /// Force tool calling (no automatic fallback).
    On,
    /// Never send tools; always inject the compact student context.
    Off,
}

/// A built-in provider preset. All presets speak the OpenAI-compatible API
/// (`/chat/completions`, `/models`), so only the base URL/model differ.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProviderPreset {
    pub id: &'static str,
    pub label_ar: &'static str,
    pub description_ar: &'static str,
    pub default_base_url: &'static str,
    pub default_model: &'static str,
    /// True when the user must supply the base URL (we do not hardcode it).
    pub needs_base_url: bool,
    pub key_placeholder: &'static str,
}

pub const PRESETS: &[ProviderPreset] = &[
    ProviderPreset {
        id: "token-harbor",
        label_ar: "Token Harbor",
        description_ar: "مزوّد متوافق مع OpenAI. الإعدادات الافتراضية جاهزة (https://tokenharbor.ai/v1 وموديل DeepSeek V4.1 Flash المجاني) — يكفي إدخال مفتاح API.",
        default_base_url: "https://tokenharbor.ai/v1",
        default_model: "deepseek-v4.1-flash:free",
        needs_base_url: false,
        key_placeholder: "thk_live_...",
    },
    ProviderPreset {
        id: "openai-compatible",
        label_ar: "مزوّد متوافق مع OpenAI",
        description_ar: "أي خدمة تدعم /chat/completions و /models (مثل OpenRouter أو Groq أو Together أو Ollama).",
        default_base_url: "",
        default_model: "",
        needs_base_url: true,
        key_placeholder: "مفتاح API",
    },
    ProviderPreset {
        id: "openai",
        label_ar: "OpenAI",
        description_ar: "خدمة OpenAI الرسمية.",
        default_base_url: "https://api.openai.com/v1",
        default_model: "gpt-4o-mini",
        needs_base_url: false,
        key_placeholder: "sk-...",
    },
];

pub fn preset(id: &str) -> Option<&'static ProviderPreset> {
    PRESETS.iter().find(|p| p.id == id)
}

/// All assistant settings. The API key itself is **not** stored here; it lives
/// in the OS secret store keyed by `provider_id`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct AiSettings {
    pub provider_id: String,
    /// OpenAI-compatible base URL, usually ending in `/v1`.
    pub base_url: String,
    pub model: String,
    pub tool_mode: ToolMode,
    /// Allow the assistant to read contact messages (excluded by default).
    pub include_contact: bool,
    /// Redact name, student id, phone, email, birth date and sequence number
    /// from everything sent to the provider. On by default.
    pub redact_personal: bool,
    /// Optional extra instructions appended to the system prompt.
    pub custom_instructions: String,
    /// Cached list of model ids from `/models` (for the settings dropdown).
    pub models: Vec<String>,
    /// Learned capability: `None` = unknown, `Some(false)` = provider rejected
    /// tools, `Some(true)` = tools worked at least once.
    pub supports_tools: Option<bool>,
}

impl Default for AiSettings {
    fn default() -> Self {
        let preset = preset(DEFAULT_PROVIDER_ID).expect("default preset exists");
        Self {
            provider_id: preset.id.to_string(),
            base_url: preset.default_base_url.to_string(),
            model: preset.default_model.to_string(),
            tool_mode: ToolMode::Auto,
            include_contact: false,
            redact_personal: true,
            custom_instructions: String::new(),
            models: Vec::new(),
            supports_tools: None,
        }
    }
}

impl AiSettings {
    /// Switch to another provider preset, filling its defaults and clearing
    /// the learned capability flags. Cached models are cleared too.
    pub fn apply_preset(&mut self, preset_id: &str) -> bool {
        let Some(p) = preset(preset_id) else {
            return false;
        };
        self.provider_id = p.id.to_string();
        self.base_url = p.default_base_url.to_string();
        self.model = p.default_model.to_string();
        self.models.clear();
        self.supports_tools = None;
        true
    }
}
