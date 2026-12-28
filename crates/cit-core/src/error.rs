use thiserror::Error;

/// Every error that can leave `cit-core`.
///
/// `Display` messages are safe to show to the user (Arabic, no secrets).
/// Technical details stay in the variant payload for logs/debugging.
#[derive(Debug, Error)]
pub enum CoreError {
    #[error("تعذر الاتصال بالمنظومة. تحقق من اتصالك بالإنترنت.")]
    Network(String),

    #[error("انتهت الجلسة. يرجى تسجيل الدخول مرة أخرى.")]
    SessionExpired,

    #[error("رقم القيد أو كلمة المرور غير صحيحة.")]
    InvalidCredentials,

    #[error("استجابة غير متوقعة من المنظومة (رمز {status}).")]
    Http { status: u16 },

    #[error("تعذر قراءة صفحة {page}: {message}")]
    Parse { page: String, message: String },

    #[error("حدث خطأ في التخزين المحلي: {0}")]
    Storage(String),

    #[error("تعذر الوصول إلى مخزن الأسرار: {0}")]
    Secret(String),

    #[error("{0}")]
    Other(String),
}

impl CoreError {
    pub fn network(err: impl std::fmt::Display) -> Self {
        CoreError::Network(err.to_string())
    }

    pub fn parse(page: impl Into<String>, message: impl Into<String>) -> Self {
        CoreError::Parse {
            page: page.into(),
            message: message.into(),
        }
    }

    pub fn storage(err: impl std::fmt::Display) -> Self {
        CoreError::Storage(err.to_string())
    }

    pub fn secret(err: impl std::fmt::Display) -> Self {
        CoreError::Secret(err.to_string())
    }

    /// Stable machine-readable code for the frontend.
    pub fn code(&self) -> &'static str {
        match self {
            CoreError::Network(_) => "network",
            CoreError::SessionExpired => "session_expired",
            CoreError::InvalidCredentials => "invalid_credentials",
            CoreError::Http { .. } => "http",
            CoreError::Parse { .. } => "parse",
            CoreError::Storage(_) => "storage",
            CoreError::Secret(_) => "secret",
            CoreError::Other(_) => "other",
        }
    }
}

impl From<rusqlite::Error> for CoreError {
    fn from(err: rusqlite::Error) -> Self {
        CoreError::storage(err)
    }
}
