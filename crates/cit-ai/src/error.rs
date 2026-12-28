use thiserror::Error;

/// Errors produced by the AI layer. `Display` messages are user-facing Arabic
/// and never contain secrets.
#[derive(Debug, Error)]
pub enum AiError {
    #[error("لم يتم إعداد مساعد الذكاء الاصطناعي بعد. أضف مفتاح API واسم الموديل من الإعدادات.")]
    NotConfigured,

    #[error("الإعدادات غير مكتملة: {0}")]
    InvalidConfig(String),

    #[error("مفتاح API غير صالح أو منتهي الصلاحية.")]
    Unauthorized,

    #[error("الموديل المطلوب غير متاح: {0}")]
    ModelNotFound(String),

    #[error("تم تجاوز حد الطلبات المسموح لدى المزوّد. حاول بعد قليل.")]
    RateLimited,

    #[error("تعذر الاتصال بمزوّد الذكاء الاصطناعي. تحقق من الاتصال وعنوان الخدمة.")]
    Network(String),

    #[error("رفض المزوّد الطلب: {0}")]
    BadRequest(String),

    #[error("خطأ من المزوّد (رمز {status}): {message}")]
    Http { status: u16, message: String },

    #[error("تم إلغاء الطلب.")]
    Cancelled,

    #[error("تعذر قراءة استجابة المزوّد: {0}")]
    Protocol(String),

    #[error("حدث خطأ في التخزين المحلي: {0}")]
    Storage(String),

    #[error("{0}")]
    Other(String),
}

impl AiError {
    /// Stable machine-readable code for the frontend.
    pub fn code(&self) -> &'static str {
        match self {
            AiError::NotConfigured => "not_configured",
            AiError::InvalidConfig(_) => "invalid_config",
            AiError::Unauthorized => "unauthorized",
            AiError::ModelNotFound(_) => "model_not_found",
            AiError::RateLimited => "rate_limited",
            AiError::Network(_) => "network",
            AiError::BadRequest(_) => "bad_request",
            AiError::Http { .. } => "http",
            AiError::Cancelled => "cancelled",
            AiError::Protocol(_) => "protocol",
            AiError::Storage(_) => "storage",
            AiError::Other(_) => "other",
        }
    }
}

impl From<cit_core::CoreError> for AiError {
    fn from(err: cit_core::CoreError) -> Self {
        AiError::Storage(err.to_string())
    }
}

impl From<rusqlite::Error> for AiError {
    fn from(err: rusqlite::Error) -> Self {
        AiError::Storage(err.to_string())
    }
}
