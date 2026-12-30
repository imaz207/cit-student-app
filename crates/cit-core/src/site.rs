//! Anonymous HTTP client for the public college website (`https://cit.edu.ly`).
//!
//! Used only to read the official announcements board. It is completely
//! separate from the student portal client: no cookies, no login, no student
//! data ever leaves through this client.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use reqwest::Client;
use tokio::sync::Mutex as AsyncMutex;
use url::Url;

use crate::error::CoreError;

pub const SITE_BASE_URL: &str = "https://cit.edu.ly";
pub const SITE_HOST: &str = "cit.edu.ly";
const ANNOUNCEMENTS_PATH: &str = "/sitepages/announcement.php";
#[cfg(target_os = "android")]
const USER_AGENT: &str = concat!("CIT-Student-App/", env!("CARGO_PKG_VERSION"), " (Android)");
#[cfg(not(target_os = "android"))]
const USER_AGENT: &str = concat!("CIT-Student-App/", env!("CARGO_PKG_VERSION"), " (Windows)");

/// Hard cap for any page fetched from the college website. The homepage is
/// roughly 250 KB; 2 MB leaves generous room for growth.
const MAX_HTML_BYTES: usize = 2 * 1024 * 1024;

fn validate_site_base(raw: &str) -> Result<String, CoreError> {
    let s = raw.trim().trim_end_matches('/');
    let url = Url::parse(s).map_err(|_| CoreError::Other("عنوان موقع الكلية غير صالح.".into()))?;
    let host = url.host_str().unwrap_or("");
    if !url.username().is_empty() || url.password().is_some() {
        return Err(CoreError::Other(
            "عنوان موقع الكلية يجب ألا يحتوي على بيانات دخول.".into(),
        ));
    }
    if url.query().is_some() || url.fragment().is_some() {
        return Err(CoreError::Other(
            "عنوان موقع الكلية يجب ألا يحتوي على معاملات استعلام.".into(),
        ));
    }
    let is_local = matches!(host, "localhost" | "127.0.0.1" | "::1");
    let allowed =
        (url.scheme() == "https" && host == SITE_HOST) || (url.scheme() == "http" && is_local);
    if !allowed {
        return Err(CoreError::Other(format!(
            "مضيف موقع الكلية غير مسموح: {host}"
        )));
    }
    Ok(s.to_string())
}

async fn read_limited(mut resp: reqwest::Response) -> Result<Vec<u8>, CoreError> {
    if let Some(len) = resp.content_length() {
        if len > MAX_HTML_BYTES as u64 {
            return Err(CoreError::parse(
                "الإعلانات",
                "استجابة الموقع أكبر من الحد المسموح",
            ));
        }
    }
    let mut out: Vec<u8> = Vec::new();
    while let Some(chunk) = resp.chunk().await.map_err(CoreError::network)? {
        if out.len().saturating_add(chunk.len()) > MAX_HTML_BYTES {
            return Err(CoreError::parse(
                "الإعلانات",
                "استجابة الموقع أكبر من الحد المسموح",
            ));
        }
        out.extend_from_slice(&chunk);
    }
    Ok(out)
}

/// Anonymous client restricted to the fixed college website host.
///
/// - HTTPS is required (plain HTTP only for loopback mock servers in tests).
/// - Redirects are not followed.
/// - Requests are serialized with a minimum interval to stay polite.
pub struct CitSiteClient {
    http: Client,
    base_url: String,
    gate: AsyncMutex<Option<Instant>>,
    min_interval: Duration,
    last_used: Mutex<Option<Instant>>,
}

impl CitSiteClient {
    pub fn new() -> Result<Self, CoreError> {
        Self::with_min_interval(SITE_BASE_URL, Duration::from_millis(300))
    }

    pub fn with_min_interval(
        base_url: impl Into<String>,
        min_interval: Duration,
    ) -> Result<Self, CoreError> {
        let raw = base_url.into();
        let base_url = validate_site_base(&raw)?;
        let http = Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(15))
            .user_agent(USER_AGENT)
            .build()
            .map_err(CoreError::network)?;
        Ok(Self {
            http,
            base_url,
            gate: AsyncMutex::new(None),
            min_interval,
            last_used: Mutex::new(None),
        })
    }

    async fn throttle(&self) {
        let mut gate = self.gate.lock().await;
        if let Some(last) = *gate {
            let elapsed = last.elapsed();
            if elapsed < self.min_interval {
                tokio::time::sleep(self.min_interval - elapsed).await;
            }
        }
        *gate = Some(Instant::now());
    }

    fn mark_used(&self) {
        *self.last_used.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
    }

    /// When the last successful request was made (for diagnostics/tests).
    pub fn last_used(&self) -> Option<Instant> {
        *self.last_used.lock().unwrap_or_else(|e| e.into_inner())
    }

    async fn get_html(&self, path: &str) -> Result<String, CoreError> {
        self.throttle().await;
        let url = format!("{}{}", self.base_url, path);
        let resp = self.http.get(&url).send().await.map_err(|_| {
            CoreError::Other("تعذر الاتصال بموقع الكلية. تحقق من اتصالك بالإنترنت.".into())
        })?;
        if !resp.status().is_success() {
            return Err(CoreError::Other(format!(
                "تعذر جلب الإعلانات من موقع الكلية (رمز {}).",
                resp.status().as_u16()
            )));
        }
        let bytes = read_limited(resp).await?;
        let html = String::from_utf8(bytes)
            .map_err(|_| CoreError::parse("الإعلانات", "ترميز استجابة الموقع غير صالح"))?;
        self.mark_used();
        Ok(html)
    }

    /// Fetch the college homepage (contains the announcements board).
    pub async fn fetch_home(&self) -> Result<String, CoreError> {
        self.get_html("/").await
    }

    /// Fetch one announcement detail page by its numeric id.
    pub async fn fetch_announcement(&self, id: i64) -> Result<String, CoreError> {
        if !(1..=1_000_000_000).contains(&id) {
            return Err(CoreError::Other("رقم الإعلان غير صالح.".into()));
        }
        self.get_html(&format!("{ANNOUNCEMENTS_PATH}?id={id}"))
            .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_college_https_host_is_allowed() {
        assert!(validate_site_base("https://cit.edu.ly").is_ok());
        assert!(validate_site_base("https://cit.edu.ly/").is_ok());
        assert!(validate_site_base("http://cit.edu.ly").is_err());
        assert!(validate_site_base("https://cit.edu.ly.evil.example").is_err());
        assert!(validate_site_base("https://erp.cit.edu.ly").is_err());
        assert!(validate_site_base("https://user:pass@cit.edu.ly").is_err());
        assert!(validate_site_base("https://cit.edu.ly/?x=1").is_err());
        assert!(validate_site_base("http://127.0.0.1:8080").is_ok());
    }
}
