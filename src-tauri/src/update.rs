//! Update check against the public GitHub Releases API.
//!
//! Only a single anonymous HTTPS request is made (no user data, no cookies).
//! Any failure is reported as an error the UI silently ignores.

use std::cmp::Ordering;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::error::AppError;

pub const LATEST_RELEASE_API: &str =
    "https://api.github.com/repos/imaz207/cit-student-app/releases/latest";
pub const LATEST_RELEASE_URL: &str = "https://github.com/imaz207/cit-student-app/releases/latest";
pub const FEEDBACK_URL: &str = "https://github.com/imaz207/cit-student-app/issues/new";

const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
const MAX_BODY_BYTES: usize = 256 * 1024;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub available: bool,
    pub current_version: String,
    pub latest_version: String,
    pub url: String,
}

#[derive(Debug, Deserialize)]
struct ReleasePayload {
    tag_name: Option<String>,
}

/// Parse a dotted numeric version such as `1.2.3` or `v1.2.3`.
/// Pre-release/build suffixes (`-beta.1`, `+abc`) are ignored.
pub fn parse_version(raw: &str) -> Option<Vec<u64>> {
    let trimmed = raw.trim();
    let trimmed = trimmed
        .strip_prefix('v')
        .or_else(|| trimmed.strip_prefix('V'))
        .unwrap_or(trimmed);
    let core = trimmed.split(['-', '+']).next().unwrap_or("");
    if core.is_empty() || core.len() > 32 {
        return None;
    }
    let mut parts = Vec::new();
    for piece in core.split('.') {
        if piece.is_empty() || piece.len() > 9 || !piece.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        parts.push(piece.parse::<u64>().ok()?);
    }
    if parts.is_empty() || parts.len() > 4 {
        return None;
    }
    Some(parts)
}

fn cmp_versions(a: &[u64], b: &[u64]) -> Ordering {
    let len = a.len().max(b.len());
    for i in 0..len {
        let x = a.get(i).copied().unwrap_or(0);
        let y = b.get(i).copied().unwrap_or(0);
        match x.cmp(&y) {
            Ordering::Equal => continue,
            other => return other,
        }
    }
    Ordering::Equal
}

/// `Some(true)` when `latest` is strictly newer than `current`.
pub fn is_newer(latest: &str, current: &str) -> Option<bool> {
    let a = parse_version(latest)?;
    let b = parse_version(current)?;
    Some(cmp_versions(&a, &b) == Ordering::Greater)
}

/// Parse the GitHub release JSON body. Returns `None` when the payload is not a
/// usable release object. The download URL is always our fixed releases page,
/// never a value taken from the response.
pub fn parse_release(body: &str, current: &str) -> Option<UpdateInfo> {
    let payload: ReleasePayload = serde_json::from_str(body).ok()?;
    let latest = payload.tag_name?.trim().to_string();
    parse_version(&latest)?;
    let current = current.trim();
    parse_version(current)?;
    Some(UpdateInfo {
        available: is_newer(&latest, current).unwrap_or(false),
        current_version: current.to_string(),
        latest_version: latest,
        url: LATEST_RELEASE_URL.to_string(),
    })
}

async fn check_update_inner() -> Result<UpdateInfo, AppError> {
    let client = reqwest::Client::builder()
        .connect_timeout(CONNECT_TIMEOUT)
        .timeout(REQUEST_TIMEOUT)
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|_| AppError::new("update_failed", "تعذّر تجهيز طلب التحقق من التحديثات."))?;
    let mut response = client
        .get(LATEST_RELEASE_API)
        .header("Accept", "application/vnd.github+json")
        .header("X-GitHub-Api-Version", "2022-11-28")
        .header("User-Agent", format!("CIT-Student/{CURRENT_VERSION}"))
        .send()
        .await
        .map_err(|_| AppError::new("network", "تعذّر الاتصال بالإنترنت للتحقق من التحديثات."))?;
    if !response.status().is_success() {
        return Err(AppError::new(
            "update_failed",
            "تعذّر التحقق من وجود تحديثات حالياً.",
        ));
    }
    let mut body = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| AppError::new("network", "انقطع الاتصال أثناء التحقق من التحديثات."))?
    {
        if body.len() + chunk.len() > MAX_BODY_BYTES {
            return Err(AppError::new(
                "update_failed",
                "استجابة التحقق من التحديثات أكبر من المسموح.",
            ));
        }
        body.extend_from_slice(&chunk);
    }
    let text = std::str::from_utf8(&body)
        .map_err(|_| AppError::new("update_failed", "استجابة غير صالحة من خدمة التحديثات."))?;
    parse_release(text, CURRENT_VERSION)
        .ok_or_else(|| AppError::new("update_failed", "استجابة غير صالحة من خدمة التحديثات."))
}

/// Ask GitHub for the latest release and compare it with this build.
#[tauri::command]
pub async fn check_update() -> Result<UpdateInfo, AppError> {
    check_update_inner().await
}

/// Open the public "latest release" page in the user's default browser.
/// The URL is a compile-time constant, never taken from the frontend.
#[tauri::command]
pub fn open_latest_release() -> Result<(), AppError> {
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("rundll32.exe")
            .args(["url.dll,FileProtocolHandler", LATEST_RELEASE_URL])
            .spawn()
            .map(|_| ())
            .map_err(|_| AppError::new("open_failed", "تعذّر فتح صفحة التنزيل في المتصفح."))
    }
    #[cfg(not(target_os = "windows"))]
    {
        Err(AppError::new(
            "unsupported",
            "فتح المتصفح غير مدعوم على هذا النظام.",
        ))
    }
}

/// Open the public issue tracker so the user can send feedback.
/// The URL is a compile-time constant, never taken from the frontend.
#[tauri::command]
pub fn open_feedback() -> Result<(), AppError> {
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("rundll32.exe")
            .args(["url.dll,FileProtocolHandler", FEEDBACK_URL])
            .spawn()
            .map(|_| ())
            .map_err(|_| AppError::new("open_failed", "تعذّر فتح صفحة الملاحظات في المتصفح."))
    }
    #[cfg(not(target_os = "windows"))]
    {
        Err(AppError::new(
            "unsupported",
            "فتح المتصفح غير مدعوم على هذا النظام.",
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_compares_versions() {
        assert_eq!(parse_version("v1.2.3"), Some(vec![1, 2, 3]));
        assert_eq!(parse_version("1.10"), Some(vec![1, 10]));
        assert_eq!(parse_version("1.2.3-beta.1"), Some(vec![1, 2, 3]));
        assert_eq!(parse_version("1.2.3+meta"), Some(vec![1, 2, 3]));
        assert_eq!(parse_version("abc"), None);
        assert_eq!(parse_version("1..2"), None);
        assert_eq!(parse_version(""), None);
        assert_eq!(is_newer("1.2.0", "1.1.9"), Some(true));
        assert_eq!(is_newer("1.2.0", "1.2"), Some(false));
        assert_eq!(is_newer("1.0.0", "1.0.0"), Some(false));
        assert_eq!(is_newer("1.0.1", "1.0"), Some(true));
        assert_eq!(is_newer("bad", "1.0.0"), None);
    }

    #[test]
    fn parses_release_payload_and_fixes_url() {
        let info = parse_release(
            r#"{"tag_name":"v1.1.0","html_url":"https://evil.example/x"}"#,
            "1.0.0",
        )
        .expect("valid payload");
        assert!(info.available);
        assert_eq!(info.current_version, "1.0.0");
        assert_eq!(info.latest_version, "v1.1.0");
        assert_eq!(info.url, LATEST_RELEASE_URL);

        let same = parse_release(r#"{"tag_name":"v1.0.0"}"#, "1.0.0").expect("valid payload");
        assert!(!same.available);

        let older = parse_release(r#"{"tag_name":"0.9.0"}"#, "1.0.0").expect("valid payload");
        assert!(!older.available);

        assert!(parse_release("not json", "1.0.0").is_none());
        assert!(parse_release(r#"{"tag_name":"beta"}"#, "1.0.0").is_none());
        assert!(parse_release("{}", "1.0.0").is_none());
    }
}
