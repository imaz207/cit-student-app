use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use reqwest::header::{HeaderMap, ACCEPT, CONTENT_TYPE, COOKIE, LOCATION, SET_COOKIE};
use reqwest::{Client, Response, StatusCode};
use tokio::sync::Mutex as AsyncMutex;
use url::Url;

use crate::error::CoreError;
use crate::models::{
    ContactPage, CoursesPage, Dashboard, ExamSchedule, GenericPage, RequiredPlan, Timetable,
    Transcript,
};
use crate::parsers;

pub const DEFAULT_BASE_URL: &str = "https://erp.cit.edu.ly";

pub const LOGIN_PATH: &str = "/resultab/index.php";
pub const DASHBOARD_PATH: &str = "/resultab/dashboard.php";
pub const TIMETABLE_PATH: &str = "/resultab/timetable.php";
pub const EXAMS_PATH: &str = "/resultab/exams.php";
pub const COURSES_PATH: &str = "/resultab/courses.php";
pub const TRANSCRIPT_PATH: &str = "/resultab/transcript.php";
pub const PLAN_PATH: &str = "/resultab/coursesplan.php";
pub const CONTACT_PATH: &str = "/resultab/contact.php";
pub const RESULT_PATH: &str = "/resultab/result.php";
pub const LOGOUT_PATH: &str = "/resultab/logout.php";

#[cfg(target_os = "android")]
const USER_AGENT: &str = concat!("CIT-Student-App/", env!("CARGO_PKG_VERSION"), " (Android)");
#[cfg(not(target_os = "android"))]
const USER_AGENT: &str = concat!("CIT-Student-App/", env!("CARGO_PKG_VERSION"), " (Windows)");

/// Hard caps on what we are willing to read from the portal (defence against
/// a misbehaving or compromised server exhausting memory).
const MAX_HTML_BYTES: usize = 4 * 1024 * 1024;
const MAX_PHOTO_BYTES: usize = 5 * 1024 * 1024;
const MAX_SESSION_COOKIE_LEN: usize = 256;
const MAX_STUDENT_ID_CHARS: usize = 64;
const MAX_PASSWORD_BYTES: usize = 256;

/// Validate and canonicalize the portal base URL.
///
/// HTTPS is required; plain HTTP is accepted only for loopback hosts (local
/// mock servers in tests/CLI). Credentials, query strings and fragments are
/// rejected so the session cookie can never be sent to an unexpected target.
pub fn validate_base_url(raw: &str) -> Result<String, CoreError> {
    let s = raw.trim().trim_end_matches('/');
    let url = Url::parse(s).map_err(|_| CoreError::Other("عنوان المنظومة غير صالح.".into()))?;
    let host = url.host_str().unwrap_or("");
    if host.is_empty() {
        return Err(CoreError::Other(
            "عنوان المنظومة يجب أن يحتوي على اسم النطاق.".into(),
        ));
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err(CoreError::Other(
            "عنوان المنظومة يجب ألا يحتوي على بيانات دخول.".into(),
        ));
    }
    if url.query().is_some() || url.fragment().is_some() {
        return Err(CoreError::Other(
            "عنوان المنظومة يجب ألا يحتوي على معاملات استعلام.".into(),
        ));
    }
    let is_local = matches!(host, "localhost" | "127.0.0.1" | "::1");
    if url.scheme() != "https" && !(url.scheme() == "http" && is_local) {
        return Err(CoreError::Other(
            "يجب أن يكون عنوان المنظومة https://.".into(),
        ));
    }
    Ok(s.to_string())
}

fn page_label(path: &str) -> &'static str {
    match path {
        DASHBOARD_PATH => "الرئيسية",
        TIMETABLE_PATH => "جدول المحاضرات",
        EXAMS_PATH => "جدول الامتحانات",
        COURSES_PATH => "المقررات",
        TRANSCRIPT_PATH => "كشف الدرجات",
        PLAN_PATH => "الخطة الدراسية",
        CONTACT_PATH => "التواصل",
        RESULT_PATH => "النتيجة",
        _ => "المنظومة",
    }
}

/// Read a response body while enforcing a hard byte limit.
async fn read_limited(mut resp: Response, max: usize, page: &str) -> Result<Vec<u8>, CoreError> {
    if let Some(len) = resp.content_length() {
        if len > max as u64 {
            return Err(CoreError::parse(
                page,
                "استجابة المنظومة أكبر من الحد المسموح",
            ));
        }
    }
    let mut out: Vec<u8> = Vec::new();
    while let Some(chunk) = resp.chunk().await.map_err(CoreError::network)? {
        if out.len().saturating_add(chunk.len()) > max {
            return Err(CoreError::parse(
                page,
                "استجابة المنظومة أكبر من الحد المسموح",
            ));
        }
        out.extend_from_slice(&chunk);
    }
    Ok(out)
}

fn clean_cookie_value(value: &str) -> Option<String> {
    let v = value.trim().trim_matches('"');
    if v.is_empty() || v.len() > MAX_SESSION_COOKIE_LEN {
        return None;
    }
    if v.chars()
        .all(|c| c.is_ascii_graphic() && c != ';' && c != ',' && c != '"' && c != '\\')
    {
        Some(v.to_string())
    } else {
        None
    }
}

/// Result of probing `result.php`.
#[derive(Debug, Clone, PartialEq)]
pub enum ResultProbe {
    /// The portal redirects to the evaluation form: results are locked.
    Blocked,
    /// The results page is accessible; parsed as a generic page for now.
    Available(GenericPage),
}

/// A profile photo fetched with the authenticated session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Photo {
    pub bytes: Vec<u8>,
    pub content_type: String,
}

/// HTTP client for the CIT Misrata student portal.
///
/// - HTTPS/base URL is fixed at construction (single host).
/// - Redirects are **not** followed automatically: a redirect to `index.php`
///   means the session expired and is surfaced as [`CoreError::SessionExpired`].
/// - Requests are serialized with a minimum interval to stay polite to the
///   portal server.
pub struct CitClient {
    http: Client,
    base_url: String,
    session: Mutex<Option<String>>,
    gate: AsyncMutex<Option<Instant>>,
    min_interval: Duration,
}

impl CitClient {
    pub fn new(base_url: impl Into<String>) -> Result<Self, CoreError> {
        Self::with_min_interval(base_url, Duration::from_millis(300))
    }

    pub fn default_client() -> Result<Self, CoreError> {
        Self::new(DEFAULT_BASE_URL)
    }

    pub fn with_min_interval(
        base_url: impl Into<String>,
        min_interval: Duration,
    ) -> Result<Self, CoreError> {
        let raw = base_url.into();
        let base_url = validate_base_url(&raw)?;
        let http = Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(30))
            .user_agent(USER_AGENT)
            .build()
            .map_err(CoreError::network)?;
        Ok(Self {
            http,
            base_url,
            session: Mutex::new(None),
            gate: AsyncMutex::new(None),
            min_interval,
        })
    }

    /// The raw `PHPSESSID` value of the current session, if any.
    pub fn session_cookie(&self) -> Option<String> {
        self.session
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    pub fn set_session_cookie(&self, value: Option<String>) {
        *self.session.lock().unwrap_or_else(|e| e.into_inner()) =
            value.as_deref().and_then(clean_cookie_value);
    }

    pub fn clear_session(&self) {
        self.set_session_cookie(None);
    }

    fn url(&self, path: &str) -> String {
        format!("{}{}", self.base_url, path)
    }

    fn cookie_header(&self) -> Option<String> {
        self.session_cookie().map(|sid| format!("PHPSESSID={sid}"))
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

    /// Log in with registration number + password.
    ///
    /// The portal answers a successful login with `302 -> dashboard.php` and a
    /// fresh `PHPSESSID`; wrong credentials re-render the login page (`200`).
    pub async fn login(&self, student_id: &str, password: &str) -> Result<(), CoreError> {
        let sid = student_id.trim();
        if sid.is_empty()
            || password.is_empty()
            || sid.chars().count() > MAX_STUDENT_ID_CHARS
            || password.len() > MAX_PASSWORD_BYTES
            || sid.chars().any(char::is_control)
            || password.chars().any(char::is_control)
        {
            return Err(CoreError::InvalidCredentials);
        }
        self.throttle().await;
        let resp = self
            .http
            .post(self.url(LOGIN_PATH))
            .header(ACCEPT, "text/html,application/xhtml+xml")
            .form(&[("username", sid), ("Password", password), ("login", "")])
            .send()
            .await
            .map_err(CoreError::network)?;

        let status = resp.status();
        let location = header_str(resp.headers(), LOCATION.as_str());
        let cookies = parse_set_cookies(resp.headers());
        let content_type = header_str(resp.headers(), CONTENT_TYPE.as_str());
        let cf_mitigated = header_str(resp.headers(), "cf-mitigated");

        if status.is_redirection() {
            if location.to_ascii_lowercase().contains("dashboard.php") {
                if let Some(new_sid) = cookies.get("PHPSESSID") {
                    self.set_session_cookie(Some(new_sid.clone()));
                    return Ok(());
                }
                if self.session_cookie().is_some() {
                    return Ok(());
                }
                return Err(CoreError::UnexpectedPortalResponse);
            }
            let lower_loc = location.to_ascii_lowercase();
            if lower_loc.contains("index.php") || lower_loc.contains("login") {
                return Err(CoreError::InvalidCredentials);
            }
            if has_any_marker(&location, SECURITY_CHALLENGE_MARKERS)
                || cf_mitigated.to_ascii_lowercase().contains("challenge")
            {
                return Err(CoreError::PortalSecurityChallenge);
            }
            if has_any_marker(&location, MAINTENANCE_MARKERS) {
                return Err(CoreError::PortalMaintenance);
            }
            return Err(CoreError::Http {
                status: status.as_u16(),
            });
        }

        // Read a bounded body so 200 pages can be classified (login form vs.
        // maintenance/challenge/unexpected HTML); response objects are consumed.
        let body = read_limited(resp, MAX_HTML_BYTES, "تسجيل الدخول").await?;
        let html = String::from_utf8_lossy(&body);
        let is_html = content_type.to_ascii_lowercase().contains("html") || html.contains("<html");
        classify_login_response(status, &html, is_html, &cf_mitigated)
    }

    /// Best-effort logout on the portal, then always clear the local session.
    pub async fn logout(&self) {
        let _ = self.send_get(LOGOUT_PATH, true, "text/html").await;
        self.clear_session();
    }

    async fn send_get(
        &self,
        path: &str,
        with_cookie: bool,
        accept: &str,
    ) -> Result<Response, CoreError> {
        self.throttle().await;
        let mut req = self.http.get(self.url(path)).header(ACCEPT, accept);
        if with_cookie {
            if let Some(cookie) = self.cookie_header() {
                req = req.header(COOKIE, cookie);
            }
        }
        req.send().await.map_err(CoreError::network)
    }

    /// GET a portal page that requires an authenticated session.
    async fn get_html(&self, path: &str) -> Result<String, CoreError> {
        let resp = self
            .send_get(path, true, "text/html,application/xhtml+xml")
            .await?;
        let status = resp.status();
        if status == StatusCode::OK {
            let bytes = read_limited(resp, MAX_HTML_BYTES, page_label(path)).await?;
            return Ok(String::from_utf8_lossy(&bytes).into_owned());
        }
        if status.is_redirection() {
            let loc = header_str(resp.headers(), LOCATION.as_str());
            if loc.to_ascii_lowercase().contains("index.php") {
                return Err(CoreError::SessionExpired);
            }
            return Err(CoreError::Http {
                status: status.as_u16(),
            });
        }
        Err(CoreError::Http {
            status: status.as_u16(),
        })
    }

    pub async fn fetch_dashboard(&self) -> Result<Dashboard, CoreError> {
        let html = self.get_html(DASHBOARD_PATH).await?;
        parsers::parse_dashboard(&html)
    }

    pub async fn fetch_timetable(&self) -> Result<Timetable, CoreError> {
        let html = self.get_html(TIMETABLE_PATH).await?;
        parsers::parse_timetable(&html)
    }

    pub async fn fetch_exams(&self) -> Result<ExamSchedule, CoreError> {
        let html = self.get_html(EXAMS_PATH).await?;
        parsers::parse_exams(&html)
    }

    pub async fn fetch_courses(&self) -> Result<CoursesPage, CoreError> {
        let html = self.get_html(COURSES_PATH).await?;
        parsers::parse_courses(&html)
    }

    pub async fn fetch_transcript(&self) -> Result<Transcript, CoreError> {
        let html = self.get_html(TRANSCRIPT_PATH).await?;
        parsers::parse_transcript(&html)
    }

    pub async fn fetch_plan(&self) -> Result<RequiredPlan, CoreError> {
        let html = self.get_html(PLAN_PATH).await?;
        parsers::parse_plan(&html)
    }

    pub async fn fetch_contact(&self) -> Result<ContactPage, CoreError> {
        let html = self.get_html(CONTACT_PATH).await?;
        parsers::parse_contact(&html)
    }

    /// Probe `result.php`: blocked waiting for the evaluation form, or available.
    pub async fn fetch_result(&self) -> Result<ResultProbe, CoreError> {
        let resp = self
            .send_get(RESULT_PATH, true, "text/html,application/xhtml+xml")
            .await?;
        let status = resp.status();
        if status == StatusCode::OK {
            let bytes = read_limited(resp, MAX_HTML_BYTES, page_label(RESULT_PATH)).await?;
            let html = String::from_utf8_lossy(&bytes);
            return Ok(ResultProbe::Available(parsers::parse_generic_page(&html)));
        }
        if status.is_redirection() {
            let loc = header_str(resp.headers(), LOCATION.as_str()).to_ascii_lowercase();
            if loc.contains("thisterm") {
                return Ok(ResultProbe::Blocked);
            }
            if loc.contains("index.php") {
                return Err(CoreError::SessionExpired);
            }
            return Err(CoreError::Http {
                status: status.as_u16(),
            });
        }
        Err(CoreError::Http {
            status: status.as_u16(),
        })
    }

    /// Fetch a profile photo (relative to `/resultab/`), requires the session.
    pub async fn fetch_photo(&self, rel_path: &str) -> Result<Photo, CoreError> {
        let clean = rel_path.trim();
        if clean.is_empty()
            || clean.contains("..")
            || clean.contains(':')
            || clean.contains('\\')
            || clean.starts_with("//")
        {
            return Err(CoreError::parse("الصورة الشخصية", "مسار صورة غير صالح"));
        }
        let path = format!("/resultab/{}", clean.trim_start_matches('/'));
        let resp = self.send_get(&path, true, "image/*,*/*").await?;
        let status = resp.status();
        if status.is_redirection() {
            let loc = header_str(resp.headers(), LOCATION.as_str()).to_ascii_lowercase();
            if loc.contains("index.php") {
                return Err(CoreError::SessionExpired);
            }
            return Err(CoreError::Http {
                status: status.as_u16(),
            });
        }
        if status != StatusCode::OK {
            return Err(CoreError::Http {
                status: status.as_u16(),
            });
        }
        let raw_ct = header_str(resp.headers(), CONTENT_TYPE.as_str()).to_ascii_lowercase();
        let ct = raw_ct.split(';').next().unwrap_or("").trim();
        let content_type = match ct {
            "" | "image/jpeg" | "image/jpg" => "image/jpeg",
            "image/png" => "image/png",
            "image/webp" => "image/webp",
            "image/gif" => "image/gif",
            _ => {
                return Err(CoreError::parse("الصورة الشخصية", "نوع الصورة غير مدعوم"));
            }
        }
        .to_string();
        let bytes = read_limited(resp, MAX_PHOTO_BYTES, "الصورة الشخصية").await?;
        if bytes.is_empty() {
            return Err(CoreError::parse("الصورة الشخصية", "الصورة فارغة"));
        }
        Ok(Photo {
            bytes,
            content_type,
        })
    }
}

const MAINTENANCE_MARKERS: &[&str] = &[
    "under maintenance",
    "under construction",
    "maintenance mode",
    "scheduled maintenance",
    "temporarily unavailable",
    "service unavailable",
    "قيد الصيانة",
    "أعمال الصيانة",
    "صيانة مؤقتة",
    "تحت الصيانة",
];

const SECURITY_CHALLENGE_MARKERS: &[&str] = &[
    "just a moment",
    "checking your browser",
    "attention required",
    "cf-browser-verification",
    "cf-chl",
    "challenge-platform",
    "cloudflare",
    "captcha",
    "recaptcha",
    "hcaptcha",
    "security check",
    "ddos protection",
    "تحقق أمني",
    "التحقق الأمني",
];

fn has_any_marker(text: &str, markers: &[&str]) -> bool {
    let lower = text.to_ascii_lowercase();
    markers.iter().any(|m| lower.contains(m))
}

fn looks_like_login_form(html: &str) -> bool {
    let lower = html.to_ascii_lowercase();
    lower.contains("type=\"password\"")
        || lower.contains("type='password'")
        || (lower.contains("name=\"username\"") && lower.contains("name=\"login\""))
        || (lower.contains("name='username'") && lower.contains("name='login'"))
}

fn classify_login_response(
    status: StatusCode,
    html: &str,
    is_html: bool,
    cf_mitigated: &str,
) -> Result<(), CoreError> {
    let challenge = has_any_marker(html, SECURITY_CHALLENGE_MARKERS)
        || cf_mitigated.to_ascii_lowercase().contains("challenge")
        || (html.to_ascii_lowercase().contains("captcha"));
    let maintenance = has_any_marker(html, MAINTENANCE_MARKERS);

    if status == StatusCode::OK {
        if !is_html {
            return Err(CoreError::UnexpectedPortalResponse);
        }
        if challenge {
            return Err(CoreError::PortalSecurityChallenge);
        }
        if maintenance {
            return Err(CoreError::PortalMaintenance);
        }
        // The login form rendered again with HTTP 200 -> wrong credentials.
        if looks_like_login_form(html) {
            return Err(CoreError::InvalidCredentials);
        }
        return Err(CoreError::UnexpectedPortalResponse);
    }

    if challenge || matches!(status.as_u16(), 401 | 403 | 429) {
        return Err(CoreError::PortalSecurityChallenge);
    }
    if maintenance {
        return Err(CoreError::PortalMaintenance);
    }
    if status.is_server_error() {
        return Err(CoreError::PortalUnavailable {
            status: status.as_u16(),
        });
    }
    Err(CoreError::Http {
        status: status.as_u16(),
    })
}

fn header_str(headers: &HeaderMap, name: &str) -> String {
    headers
        .get(name)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string()
}

fn parse_set_cookies(headers: &HeaderMap) -> HashMap<String, String> {
    let mut out = HashMap::new();
    for value in headers.get_all(SET_COOKIE) {
        if let Ok(raw) = value.to_str() {
            if let Some(pair) = raw.split(';').next() {
                if let Some((k, v)) = pair.split_once('=') {
                    if let Some(v) = clean_cookie_value(v) {
                        out.insert(k.trim().to_string(), v);
                    }
                }
            }
        }
    }
    out
}
