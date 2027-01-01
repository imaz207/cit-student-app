//! Serializable command errors for the webview.

use serde::Serialize;

/// Error returned from a Tauri command. `message` is safe to show to the user
/// (Arabic) and never contains secrets.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AppError {
    pub code: String,
    pub message: String,
    /// Suggested wait in seconds for throttled errors (e.g. PIN attempts).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub retry_after_secs: Option<i64>,
}

impl AppError {
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
            retry_after_secs: None,
        }
    }

    pub fn with_retry_after_secs(mut self, secs: i64) -> Self {
        self.retry_after_secs = Some(secs.max(1));
        self
    }
}

impl std::fmt::Display for AppError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "[{}] {}", self.code, self.message)
    }
}

impl std::error::Error for AppError {}

impl From<cit_core::CoreError> for AppError {
    fn from(err: cit_core::CoreError) -> Self {
        Self::new(err.code(), err.to_string())
    }
}

impl From<cit_ai::AiError> for AppError {
    fn from(err: cit_ai::AiError) -> Self {
        Self::new(err.code(), err.to_string())
    }
}
