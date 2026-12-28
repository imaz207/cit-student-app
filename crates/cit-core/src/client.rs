use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use reqwest::header::{HeaderMap, ACCEPT, CONTENT_TYPE, COOKIE, LOCATION, SET_COOKIE};
use reqwest::{Client, Response, StatusCode};
use tokio::sync::Mutex as AsyncMutex;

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

const USER_AGENT: &str = "CIT-Student-App/0.1 (Windows)";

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
        let http = Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(30))
            .user_agent(USER_AGENT)
            .build()
            .map_err(CoreError::network)?;
        Ok(Self {
            http,
            base_url: base_url.into().trim_end_matches('/').to_string(),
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
        *self.session.lock().unwrap_or_else(|e| e.into_inner()) = value
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty());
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
        if sid.is_empty() || password.is_empty() {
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

        if status.is_redirection() {
            if location.to_ascii_lowercase().contains("dashboard.php") {
                if let Some(new_sid) = cookies.get("PHPSESSID") {
                    self.set_session_cookie(Some(new_sid.clone()));
                    return Ok(());
                }
                if self.session_cookie().is_some() {
                    return Ok(());
                }
                return Err(CoreError::Other("لم تستلم جلسة صالحة من المنظومة.".into()));
            }
            return Err(CoreError::Http {
                status: status.as_u16(),
            });
        }

        if status == StatusCode::OK {
            // Login form rendered again -> wrong credentials.
            return Err(CoreError::InvalidCredentials);
        }

        Err(CoreError::Http {
            status: status.as_u16(),
        })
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
            return resp.text().await.map_err(CoreError::network);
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
            let html = resp.text().await.map_err(CoreError::network)?;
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
        let content_type = header_str(resp.headers(), CONTENT_TYPE.as_str());
        let content_type = if content_type.is_empty() {
            "image/jpeg".to_string()
        } else {
            content_type
        };
        let bytes = resp.bytes().await.map_err(CoreError::network)?.to_vec();
        Ok(Photo {
            bytes,
            content_type,
        })
    }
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
                    out.insert(k.trim().to_string(), v.trim().to_string());
                }
            }
        }
    }
    out
}
