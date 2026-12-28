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
        id: "openai",
        label_ar: "OpenAI",
        description_ar: "خدمة OpenAI الرسمية.",
        default_base_url: "https://api.openai.com/v1",
        default_model: "gpt-4o-mini",
        needs_base_url: false,
        key_placeholder: "sk-...",
    },
    ProviderPreset {
        id: "gemini",
        label_ar: "Google Gemini",
        description_ar: "واجهة Gemini المتوافقة مع OpenAI من Google AI Studio.",
        default_base_url: "https://generativelanguage.googleapis.com/v1beta/openai",
        default_model: "gemini-2.5-flash",
        needs_base_url: false,
        key_placeholder: "AIza...",
    },
    ProviderPreset {
        id: "openrouter",
        label_ar: "OpenRouter",
        description_ar: "بوابة واحدة لمئات الموديلات من مزوّدين مختلفين.",
        default_base_url: "https://openrouter.ai/api/v1",
        default_model: "",
        needs_base_url: false,
        key_placeholder: "sk-or-...",
    },
    ProviderPreset {
        id: "groq",
        label_ar: "Groq",
        description_ar: "استدلال سريع جداً لموديلات Llama وQwen وغيرها.",
        default_base_url: "https://api.groq.com/openai/v1",
        default_model: "llama-3.3-70b-versatile",
        needs_base_url: false,
        key_placeholder: "gsk_...",
    },
    ProviderPreset {
        id: "deepseek",
        label_ar: "DeepSeek",
        description_ar: "واجهة DeepSeek الرسمية (deepseek-chat و deepseek-reasoner).",
        default_base_url: "https://api.deepseek.com/v1",
        default_model: "deepseek-chat",
        needs_base_url: false,
        key_placeholder: "sk-...",
    },
    ProviderPreset {
        id: "mistral",
        label_ar: "Mistral AI",
        description_ar: "موديلات Mistral عبر الواجهة الرسمية.",
        default_base_url: "https://api.mistral.ai/v1",
        default_model: "mistral-small-latest",
        needs_base_url: false,
        key_placeholder: "مفتاح Mistral",
    },
    ProviderPreset {
        id: "xai",
        label_ar: "xAI (Grok)",
        description_ar: "موديلات Grok من xAI.",
        default_base_url: "https://api.x.ai/v1",
        default_model: "grok-3-mini",
        needs_base_url: false,
        key_placeholder: "xai-...",
    },
    ProviderPreset {
        id: "together",
        label_ar: "Together AI",
        description_ar: "استضافة مفتوحة المصدر لموديلات Llama وQwen وDeepSeek.",
        default_base_url: "https://api.together.xyz/v1",
        default_model: "",
        needs_base_url: false,
        key_placeholder: "مفتاح Together",
    },
    ProviderPreset {
        id: "fireworks",
        label_ar: "Fireworks AI",
        description_ar: "استدلال سريع لموديلات مفتوحة المصدر.",
        default_base_url: "https://api.fireworks.ai/inference/v1",
        default_model: "",
        needs_base_url: false,
        key_placeholder: "fw_...",
    },
    ProviderPreset {
        id: "cerebras",
        label_ar: "Cerebras",
        description_ar: "استدلال فائق السرعة على معالجات Cerebras.",
        default_base_url: "https://api.cerebras.ai/v1",
        default_model: "llama-3.3-70b",
        needs_base_url: false,
        key_placeholder: "csk-...",
    },
    ProviderPreset {
        id: "perplexity",
        label_ar: "Perplexity",
        description_ar: "موديلات Sonar المتصلة بالبحث على الويب.",
        default_base_url: "https://api.perplexity.ai",
        default_model: "sonar",
        needs_base_url: false,
        key_placeholder: "pplx-...",
    },
    ProviderPreset {
        id: "moonshot",
        label_ar: "Moonshot AI (Kimi)",
        description_ar: "موديلات Kimi من Moonshot AI.",
        default_base_url: "https://api.moonshot.ai/v1",
        default_model: "",
        needs_base_url: false,
        key_placeholder: "sk-...",
    },
    ProviderPreset {
        id: "zhipu",
        label_ar: "Z.ai (GLM)",
        description_ar: "موديلات GLM من Z.ai.",
        default_base_url: "https://api.z.ai/api/paas/v4",
        default_model: "glm-4.5-flash",
        needs_base_url: false,
        key_placeholder: "مفتاح Z.ai",
    },
    ProviderPreset {
        id: "dashscope",
        label_ar: "Alibaba Qwen (DashScope)",
        description_ar: "موديلات Qwen عبر واجهة DashScope المتوافقة مع OpenAI.",
        default_base_url: "https://dashscope-intl.aliyuncs.com/compatible-mode/v1",
        default_model: "qwen-plus",
        needs_base_url: false,
        key_placeholder: "sk-...",
    },
    ProviderPreset {
        id: "github",
        label_ar: "GitHub Models",
        description_ar: "تجربة موديلات متعددة عبر GitHub Models.",
        default_base_url: "https://models.github.ai/inference",
        default_model: "openai/gpt-4o-mini",
        needs_base_url: false,
        key_placeholder: "github_pat_...",
    },
    ProviderPreset {
        id: "nebius",
        label_ar: "Nebius AI Studio",
        description_ar: "استدلال لموديلات مفتوحة المصدر.",
        default_base_url: "https://api.studio.nebius.com/v1",
        default_model: "",
        needs_base_url: false,
        key_placeholder: "مفتاح Nebius",
    },
    ProviderPreset {
        id: "sambanova",
        label_ar: "SambaNova",
        description_ar: "استدلال سريع لموديلات مفتوحة المصدر.",
        default_base_url: "https://api.sambanova.ai/v1",
        default_model: "",
        needs_base_url: false,
        key_placeholder: "مفتاح SambaNova",
    },
    ProviderPreset {
        id: "ollama",
        label_ar: "Ollama (محلي)",
        description_ar: "موديلات محلية على جهازك عبر Ollama — ضع أي قيمة للمفتاح (مثل ollama).",
        default_base_url: "http://localhost:11434/v1",
        default_model: "llama3.2",
        needs_base_url: false,
        key_placeholder: "ollama",
    },
    ProviderPreset {
        id: "lmstudio",
        label_ar: "LM Studio (محلي)",
        description_ar: "موديلات محلية عبر LM Studio — ضع أي قيمة للمفتاح.",
        default_base_url: "http://localhost:1234/v1",
        default_model: "",
        needs_base_url: false,
        key_placeholder: "lm-studio",
    },
    ProviderPreset {
        id: "vllm",
        label_ar: "vLLM (محلي)",
        description_ar: "خادم vLLM محلي متوافق مع OpenAI — ضع أي قيمة للمفتاح.",
        default_base_url: "http://localhost:8000/v1",
        default_model: "",
        needs_base_url: false,
        key_placeholder: "vllm",
    },
    ProviderPreset {
        id: "openai-compatible",
        label_ar: "مزوّد آخر (إضافة مزوّد)",
        description_ar: "أضف عنوان الخدمة (Base URL) يدوياً لأي مزوّد متوافق مع OpenAI.",
        default_base_url: "",
        default_model: "",
        needs_base_url: true,
        key_placeholder: "مفتاح API",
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
