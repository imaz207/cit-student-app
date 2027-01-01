//! Beautiful PDF export of app screens.
//!
//! Desktop: a hidden WebView window renders the print document
//! (`PrintDoc.svelte`) with the cached data, signals readiness via
//! [`print_ready`], and WebView2's `PrintToPdf` writes a real PDF file (with
//! backgrounds and A4 layout) into `Documents\CIT Student`.
//!
//! Android: the frontend renders `PrintDoc.svelte` in the current WebView
//! instead (via [`begin_export_pdf`]); when it is ready, [`print_ready`] drives
//! the WebView's `PrintDocumentAdapter` into a PDF file in app storage and the
//! native side copies it to `Downloads/CIT Student`. The built-in preview
//! activity and Android share sheet handle opening/sharing.

use std::path::{Path, PathBuf};
#[cfg(not(target_os = "android"))]
use std::time::Duration;

use serde::Serialize;
use tauri::AppHandle;
#[cfg(not(target_os = "android"))]
use tauri::Manager;

use crate::error::AppError;
use crate::state::{AppState, PrintSlot};

/// Sections that have a designed print document.
pub const PRINTABLE_SECTIONS: &[&str] = &[
    "dashboard",
    "timetable",
    "exams",
    "courses",
    "transcript",
    "plan",
    "contact",
    "result",
];

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PdfResult {
    pub path: String,
    pub file_name: String,
    pub section: String,
}

/// Ticket returned when the Android in-app print document should be shown.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportTicket {
    pub token: String,
}

/// Android print target kept in the pending print slot.
#[derive(Debug, Clone)]
pub struct PrintTarget {
    pub path: PathBuf,
    pub file_name: String,
    pub section: String,
    pub landscape: bool,
    pub account_id: String,
}

fn section_label(section: &str) -> &'static str {
    match section {
        "dashboard" => "الملخص الدراسي",
        "timetable" => "جدول المحاضرات",
        "exams" => "جدول الامتحانات",
        "courses" => "المقررات الدراسية",
        "transcript" => "كشف الدرجات",
        "plan" => "الخطة الدراسية",
        "contact" => "الرسائل والتواصل",
        "result" => "النتيجة",
        _ => "مستند",
    }
}

/// Folder where exported PDFs and calendars are stored.
#[cfg(not(target_os = "android"))]
pub fn exports_dir(app: &AppHandle) -> PathBuf {
    let base = app
        .path()
        .document_dir()
        .or_else(|_| app.path().download_dir())
        .unwrap_or_else(|_| {
            std::env::var_os("LOCALAPPDATA")
                .map(PathBuf::from)
                .unwrap_or_else(std::env::temp_dir)
                .join("cit-student-app")
        });
    base.join("CIT Student")
}

/// App-private exports folder (mapped by the plugin's `FileProvider`).
#[cfg(target_os = "android")]
pub fn exports_dir(_app: &AppHandle) -> PathBuf {
    cit_mobile::files_dir()
        .map(|dir| dir.join("cit-exports"))
        .unwrap_or_else(|_| std::env::temp_dir().join("cit-exports"))
}

fn sanitize_file_part(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => ' ',
            c if c.is_control() => ' ',
            c => c,
        })
        .collect();
    let collapsed = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    let trimmed: String = collapsed.chars().take(90).collect();
    trimmed.trim().to_string()
}

fn unique_path(dir: &Path, stem: &str) -> PathBuf {
    let stem = if stem.is_empty() { "مستند" } else { stem };
    let mut candidate = dir.join(format!("{stem}.pdf"));
    let mut n = 2;
    while candidate.exists() {
        candidate = dir.join(format!("{stem} ({n}).pdf"));
        n += 1;
    }
    candidate
}

fn export_stem(section: &str, term: &str, now: chrono::DateTime<chrono::Local>) -> String {
    sanitize_file_part(&format!(
        "{} - {} - {}",
        section_label(section),
        term,
        now.format("%Y-%m-%d")
    ))
}

/// URL shared by the hidden print window; every query value is properly
/// percent-encoded so special characters cannot inject extra parameters.
#[cfg_attr(target_os = "android", allow(dead_code))]
fn print_document_url(section: &str, token: &str, theme: &str) -> String {
    let enc = |value: &str| -> String {
        url::form_urlencoded::byte_serialize(value.as_bytes()).collect()
    };
    format!(
        "index.html?print={}&token={}&theme={}",
        enc(section),
        enc(token),
        enc(theme)
    )
}

/// Shared lock guard for every PDF export/print/open/share action.
fn ensure_pdf_unlocked(state: &AppState) -> Result<(), AppError> {
    crate::commands::ensure_unlocked(state)
}

/// An export may only complete for the account that started it, while
/// unlocked. Logging out, switching accounts or forgetting the account must
/// never write that account's data to a PDF.
fn ensure_export_account(state: &AppState, account_id: &str) -> Result<(), AppError> {
    ensure_pdf_unlocked(state)?;
    let current = state.cit.startup_state()?.account_id;
    if current.as_deref() != Some(account_id) {
        return Err(AppError::new(
            "no_account",
            "لم يعد الحساب الذي بدأ التصدير نشطاً. سجّل الدخول ثم أعد المحاولة.",
        ));
    }
    Ok(())
}

#[cfg(not(target_os = "android"))]
fn clear_print_slot(state: &AppState, token: &str) {
    let mut slot = state.print_ready.lock().unwrap_or_else(|e| e.into_inner());
    if slot.as_ref().is_some_and(|s| s.token == token) {
        *slot = None;
    }
}

/// Called by the print document once fonts and data are rendered.
///
/// Desktop: wakes the hidden export window and returns `None`. Android:
/// renders the in-app print document to a PDF and returns the saved file.
#[tauri::command]
pub async fn print_ready(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
    token: String,
) -> Result<Option<PdfResult>, AppError> {
    if let Err(err) = ensure_pdf_unlocked(&state) {
        // Discard any pending document while locked so it cannot be rendered
        // or left blocking a later export.
        let pending = {
            let mut slot = state.print_ready.lock().unwrap_or_else(|e| e.into_inner());
            slot.take()
        };
        if let Some(pending) = pending {
            if let Some(target) = pending.target {
                let _ = std::fs::remove_file(&target.path);
            }
        }
        return Err(err);
    }
    #[cfg(target_os = "android")]
    {
        use cit_mobile::CitMobileExt;
        let target = {
            let mut slot = state.print_ready.lock().unwrap_or_else(|e| e.into_inner());
            match slot.as_ref() {
                Some(pending) if pending.token == token => {
                    slot.take().and_then(|pending| pending.target)
                }
                _ => None,
            }
        };
        let Some(target) = target else {
            return Ok(None);
        };
        let payload = serde_json::json!({
            "path": target.path.to_string_lossy(),
            "landscape": target.landscape,
        });
        match app
            .cit_mobile()
            .run_async::<serde_json::Value>("renderPdf", payload)
            .await
        {
            Ok(_) => {
                if let Err(err) = ensure_export_account(&state, &target.account_id) {
                    let _ = std::fs::remove_file(&target.path);
                    return Err(err);
                }
                Ok(Some(PdfResult {
                    path: target.path.to_string_lossy().to_string(),
                    file_name: target.file_name,
                    section: target.section,
                }))
            }
            Err(message) => {
                let _ = std::fs::remove_file(&target.path);
                Err(AppError::new(
                    "pdf_failed",
                    format!("تعذّر إنشاء ملف PDF: {message}"),
                ))
            }
        }
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = app;
        let mut slot = state.print_ready.lock().unwrap_or_else(|e| e.into_inner());
        let matches = slot.as_ref().is_some_and(|s| s.token == token);
        if matches {
            if let Some(pending) = slot.take() {
                if let Some(tx) = pending.notify {
                    let _ = tx.send(());
                }
            }
        }
        Ok(None)
    }
}

/// Android: reserve a PDF target and return the token that starts the in-app
/// print document in `PrintDoc.svelte`.
#[tauri::command]
pub async fn begin_export_pdf(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
    section: String,
    theme: Option<String>,
) -> Result<ExportTicket, AppError> {
    #[cfg(target_os = "android")]
    {
        let _ = theme;
        ensure_pdf_unlocked(&state)?;
        if !PRINTABLE_SECTIONS.contains(&section.as_str()) {
            return Err(AppError::new(
                "invalid_input",
                "هذا القسم لا يدعم التصدير إلى PDF.",
            ));
        }
        let startup = state.cit.startup_state()?;
        let Some(account_id) = startup.account_id.clone() else {
            return Err(AppError::new(
                "no_account",
                "لا يوجد حساب محفوظ. سجّل الدخول أولاً.",
            ));
        };
        let term = startup
            .cached
            .as_ref()
            .and_then(|c| c.dashboard.as_ref())
            .map(|d| d.profile.term.clone())
            .filter(|t| !t.trim().is_empty())
            .unwrap_or_default();
        let dir = exports_dir(&app);
        std::fs::create_dir_all(&dir)
            .map_err(|e| AppError::new("pdf_failed", format!("تعذّر تجهيز مجلد المستندات: {e}")))?;
        let stem = export_stem(&section, &term, chrono::Local::now());
        let path = unique_path(&dir, &stem);
        let file_name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        let target = PrintTarget {
            path,
            file_name,
            section: section.clone(),
            landscape: section == "timetable",
            account_id,
        };
        let token = uuid::Uuid::new_v4().to_string();
        {
            let mut slot = state.print_ready.lock().unwrap_or_else(|e| e.into_inner());
            if slot.is_some() {
                return Err(AppError::new(
                    "busy",
                    "هناك عملية تصدير قيد التنفيذ. انتظر اكتمالها.",
                ));
            }
            *slot = Some(PrintSlot {
                token: token.clone(),
                notify: None,
                target: Some(target),
            });
        }
        Ok(ExportTicket { token })
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = (app, state, section, theme);
        Err(AppError::new(
            "unsupported",
            "هذا الأمر متاح على أندرويد فقط.",
        ))
    }
}

/// Render `section` in a hidden window and save it as a branded PDF (desktop).
#[cfg(not(target_os = "android"))]
#[tauri::command]
pub async fn export_pdf(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
    section: String,
    theme: Option<String>,
) -> Result<PdfResult, AppError> {
    export_pdf_inner(app, &state, section, theme).await
}

/// Android builds use [`begin_export_pdf`] + [`print_ready`] instead.
#[cfg(target_os = "android")]
#[tauri::command]
pub async fn export_pdf(
    _app: AppHandle,
    _state: tauri::State<'_, AppState>,
    _section: String,
    _theme: Option<String>,
) -> Result<PdfResult, AppError> {
    Err(AppError::new(
        "unsupported",
        "استخدم التصدير المدمج على أندرويد.",
    ))
}

/// Core implementation of [`export_pdf`] (also used by the dev probe example).
#[cfg(not(target_os = "android"))]
pub async fn export_pdf_inner(
    app: AppHandle,
    state: &AppState,
    section: String,
    theme: Option<String>,
) -> Result<PdfResult, AppError> {
    use tauri::{WebviewUrl, WebviewWindowBuilder};

    ensure_pdf_unlocked(state)?;
    if !PRINTABLE_SECTIONS.contains(&section.as_str()) {
        return Err(AppError::new(
            "invalid_input",
            "هذا القسم لا يدعم التصدير إلى PDF.",
        ));
    }
    let startup = state.cit.startup_state()?;
    let Some(account_id) = startup.account_id.clone() else {
        return Err(AppError::new(
            "no_account",
            "لا يوجد حساب محفوظ. سجّل الدخول أولاً.",
        ));
    };

    let token = uuid::Uuid::new_v4().to_string();
    let (tx, rx) = tokio::sync::oneshot::channel::<()>();
    {
        let mut slot = state.print_ready.lock().unwrap_or_else(|e| e.into_inner());
        if slot.is_some() {
            return Err(AppError::new(
                "busy",
                "هناك عملية تصدير قيد التنفيذ. انتظر اكتمالها.",
            ));
        }
        *slot = Some(PrintSlot {
            token: token.clone(),
            notify: Some(tx),
            target: None,
        });
    }

    let label = format!("print-{}", &token[..8]);
    // The PDF follows the user's current app theme (dark or light).
    let theme_param = match theme.as_deref().map(str::trim) {
        Some("dark") => "dark",
        _ => "light",
    };
    let url = print_document_url(&section, &token, theme_param);
    let window = match WebviewWindowBuilder::new(&app, &label, WebviewUrl::App(url.into()))
        .title("CIT Student PDF")
        .inner_size(1000.0, 1400.0)
        .visible(false)
        .skip_taskbar(true)
        .decorations(false)
        .resizable(false)
        .shadow(false)
        .build()
    {
        Ok(w) => w,
        Err(e) => {
            clear_print_slot(state, &token);
            return Err(AppError::new(
                "pdf_failed",
                format!("تعذّر تجهيز نافذة التصدير: {e}"),
            ));
        }
    };

    // Wait until the print document has loaded its data and fonts.
    let ready = tokio::time::timeout(Duration::from_secs(25), rx).await;
    if !matches!(ready, Ok(Ok(()))) {
        clear_print_slot(state, &token);
        let _ = window.close();
        ensure_pdf_unlocked(state)?;
        return Err(AppError::new(
            "pdf_failed",
            "تعذّر تجهيز مستند PDF. حاول مرة أخرى.",
        ));
    }
    // The app may have been locked or signed out while the document loaded.
    if let Err(err) = ensure_export_account(state, &account_id) {
        let _ = window.close();
        return Err(err);
    }

    let term = startup
        .cached
        .as_ref()
        .and_then(|c| c.dashboard.as_ref())
        .map(|d| d.profile.term.clone())
        .filter(|t| !t.trim().is_empty())
        .unwrap_or_default();
    let now = chrono::Local::now();
    let dir = exports_dir(&app);
    if let Err(e) = std::fs::create_dir_all(&dir) {
        let _ = window.close();
        return Err(AppError::new(
            "pdf_failed",
            format!("تعذّر إنشاء مجلد المستندات: {e}"),
        ));
    }
    let stem = export_stem(&section, &term, now);
    let path = unique_path(&dir, &stem);
    let landscape = section == "timetable";

    let path_for_print = path.clone();
    let (ptx, prx) = tokio::sync::oneshot::channel::<Result<(), String>>();
    let print_started = window.with_webview(move |webview| {
        let res = print_webview_to_pdf(&webview, &path_for_print, landscape);
        let _ = ptx.send(res);
    });
    let outcome = match print_started {
        Ok(()) => match tokio::time::timeout(Duration::from_secs(30), prx).await {
            Ok(Ok(inner)) => inner,
            Ok(Err(_)) => Err("انقطعت عملية إنشاء الملف.".to_string()),
            Err(_) => Err("انتهت مهلة إنشاء ملف PDF.".to_string()),
        },
        Err(e) => Err(format!("تعذّر بدء عملية الطباعة: {e}")),
    };
    let _ = window.close();

    match outcome {
        Ok(()) if path.exists() => {
            if let Err(err) = ensure_export_account(state, &account_id) {
                // Locked/signed out while printing: never leave a sensitive
                // export behind.
                let _ = std::fs::remove_file(&path);
                return Err(err);
            }
            let file_name = path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default();
            Ok(PdfResult {
                path: path.to_string_lossy().to_string(),
                file_name,
                section,
            })
        }
        Ok(()) => Err(AppError::new(
            "pdf_failed",
            "لم يُكتب ملف PDF. حاول مرة أخرى.",
        )),
        Err(e) => {
            let _ = std::fs::remove_file(&path);
            Err(AppError::new(
                "pdf_failed",
                format!("تعذّر إنشاء ملف PDF: {e}"),
            ))
        }
    }
}

/// Validates that `path` is an exported PDF or `.ics` file inside our exports
/// folder.
fn validated_export_path(app: &AppHandle, path: &str) -> Result<PathBuf, AppError> {
    let dir = exports_dir(app);
    let canonical_dir = std::fs::canonicalize(&dir)
        .map_err(|_| AppError::new("not_found", "ملف PDF غير موجود."))?;
    let canonical = std::fs::canonicalize(PathBuf::from(path))
        .map_err(|_| AppError::new("not_found", "ملف PDF غير موجود."))?;
    let is_allowed = canonical
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("pdf") || e.eq_ignore_ascii_case("ics"));
    if !canonical.starts_with(&canonical_dir) || !is_allowed {
        return Err(AppError::new("invalid_input", "مسار الملف غير صالح."));
    }
    Ok(canonical)
}

/// Open an exported PDF/ICS file (only files inside our exports folder are
/// allowed). Android opens PDFs in the in-app preview activity.
#[tauri::command]
pub async fn open_exported_file(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
    path: String,
) -> Result<(), AppError> {
    ensure_pdf_unlocked(&state)?;
    let canonical = validated_export_path(&app, &path)?;
    #[cfg(windows)]
    {
        std::process::Command::new("explorer.exe")
            .arg(&canonical)
            .spawn()
            .map_err(|e| AppError::new("pdf_failed", format!("تعذّر فتح الملف: {e}")))?;
        Ok(())
    }
    #[cfg(target_os = "android")]
    {
        use cit_mobile::CitMobileExt;
        let payload = serde_json::json!({ "path": canonical.to_string_lossy() });
        app.cit_mobile()
            .run_async::<serde_json::Value>("openExported", payload)
            .await
            .map_err(|e| AppError::new("pdf_failed", format!("تعذّر فتح الملف: {e}")))?;
        Ok(())
    }
    #[cfg(not(any(windows, target_os = "android")))]
    {
        let _ = (app, canonical);
        Err(AppError::new(
            "unsupported",
            "فتح الملف غير مدعوم على هذا النظام.",
        ))
    }
}

/// Share an exported PDF/ICS file with another app (Android share sheet).
#[tauri::command]
pub async fn share_exported_file(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
    path: String,
) -> Result<(), AppError> {
    ensure_pdf_unlocked(&state)?;
    let canonical = validated_export_path(&app, &path)?;
    #[cfg(target_os = "android")]
    {
        use cit_mobile::CitMobileExt;
        let payload = serde_json::json!({ "path": canonical.to_string_lossy() });
        app.cit_mobile()
            .run_async::<serde_json::Value>("shareExported", payload)
            .await
            .map_err(|e| AppError::new("pdf_failed", format!("تعذّرت مشاركة الملف: {e}")))?;
        Ok(())
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = (app, canonical);
        Err(AppError::new(
            "unsupported",
            "المشاركة متاحة على أندرويد فقط.",
        ))
    }
}

/// Print the given WebView to a PDF file using WebView2's `PrintToPdf`.
///
/// Must be called on the UI thread (from `with_webview`). Blocks while pumping
/// messages until WebView2 reports completion.
#[cfg(windows)]
pub fn print_webview_to_pdf(
    webview: &tauri::webview::PlatformWebview,
    path: &Path,
    landscape: bool,
) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;

    use webview2_com::Microsoft::Web::WebView2::Win32::{
        ICoreWebView2Environment6, ICoreWebView2_7, COREWEBVIEW2_PRINT_ORIENTATION_LANDSCAPE,
        COREWEBVIEW2_PRINT_ORIENTATION_PORTRAIT,
    };
    use webview2_com::PrintToPdfCompletedHandler;
    use windows::core::{Interface, PCWSTR};

    let wide: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    unsafe {
        let controller = webview.controller();
        let core = controller
            .CoreWebView2()
            .map_err(|e| format!("WebView2 غير جاهز: {e}"))?;
        let wv = core
            .cast::<ICoreWebView2_7>()
            .map_err(|e| format!("إصدار WebView2 لا يدعم الطباعة: {e}"))?;
        let env = webview
            .environment()
            .cast::<ICoreWebView2Environment6>()
            .map_err(|e| format!("إعدادات الطباعة غير متاحة: {e}"))?;
        let settings = env
            .CreatePrintSettings()
            .map_err(|e| format!("تعذّر إعداد الطباعة: {e}"))?;

        // A4 (8.27 × 11.69 in). WebView2 swaps width/height according to the
        // orientation, so always give portrait dimensions and let it rotate.
        let _ = settings.SetPageWidth(8.27);
        let _ = settings.SetPageHeight(11.69);
        let _ = settings.SetOrientation(if landscape {
            COREWEBVIEW2_PRINT_ORIENTATION_LANDSCAPE
        } else {
            COREWEBVIEW2_PRINT_ORIENTATION_PORTRAIT
        });
        let _ = settings.SetMarginTop(0.38);
        let _ = settings.SetMarginBottom(0.48);
        let _ = settings.SetMarginLeft(0.38);
        let _ = settings.SetMarginRight(0.38);
        let _ = settings.SetScaleFactor(1.0);
        let _ = settings.SetShouldPrintBackgrounds(true);
        let _ = settings.SetShouldPrintHeaderAndFooter(false);
        let _ = settings.SetShouldPrintSelectionOnly(false);

        let pcwstr = PCWSTR::from_raw(wide.as_ptr());
        let completed = Box::new(move |hr: windows::core::Result<()>, ok: bool| {
            if !ok {
                return Err(windows::core::Error::from(
                    windows::Win32::Foundation::E_FAIL,
                ));
            }
            hr
        });
        PrintToPdfCompletedHandler::wait_for_async_operation(
            Box::new(move |handler| {
                wv.PrintToPdf(pcwstr, &settings, &handler)?;
                Ok(())
            }),
            completed,
        )
        .map_err(|e| format!("فشلت الطباعة: {e}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cit_ai::AssistantService;
    use cit_core::announcements::AnnouncementService;
    use cit_core::secrets::MemorySecretStore;
    use cit_core::store::Store;
    use cit_core::CitService;
    use std::collections::HashMap;
    use std::sync::atomic::AtomicBool;
    use std::sync::{Arc, Mutex};

    fn test_state(locked: bool) -> AppState {
        let store = Arc::new(Store::open_in_memory().unwrap());
        let secrets: Arc<dyn cit_core::secrets::SecretStore> = Arc::new(MemorySecretStore::new());
        let announcements = Arc::new(AnnouncementService::new(store.clone()).unwrap());
        AppState {
            cit: Arc::new(CitService::new(store.clone(), secrets.clone())),
            assistant: Arc::new(AssistantService::new(store, secrets)),
            announcements,
            locked: AtomicBool::new(locked),
            pin_throttle: crate::security::PinThrottle::new(),
            active_turn: Mutex::new(None),
            print_ready: Mutex::new(None),
        }
    }

    #[test]
    fn print_document_url_encodes_all_query_parameters() {
        let url = print_document_url("كشف&x=1#y", "tok en+&=", "light");
        assert!(url.starts_with("index.html?print="));
        assert!(!url.contains("&x="));
        let parsed = url::Url::parse(&format!("https://app.local/{url}")).unwrap();
        let pairs: HashMap<String, String> = parsed.query_pairs().into_owned().collect();
        assert_eq!(pairs.get("print").map(String::as_str), Some("كشف&x=1#y"));
        assert_eq!(pairs.get("token").map(String::as_str), Some("tok en+&="));
        assert_eq!(pairs.get("theme").map(String::as_str), Some("light"));
        // Exactly the three expected parameters are present.
        assert_eq!(pairs.len(), 3);
    }

    #[test]
    fn pdf_actions_are_blocked_while_locked() {
        let locked = test_state(true);
        let err = ensure_pdf_unlocked(&locked).unwrap_err();
        assert_eq!(err.code, "locked");
        // Repeating the guard for every action (export/begin/print/open/share)
        // remains blocked and never returns an unlocked result.
        assert!(ensure_pdf_unlocked(&locked).is_err());
        assert!(ensure_pdf_unlocked(&locked).is_err());
        let unlocked = test_state(false);
        assert!(ensure_pdf_unlocked(&unlocked).is_ok());
    }

    #[test]
    fn cancelling_pending_print_removes_reserved_target() {
        let state = test_state(false);
        let path =
            std::env::temp_dir().join(format!("cit-cancel-print-{}.pdf", uuid::Uuid::new_v4()));
        std::fs::write(&path, b"%PDF-1.4").unwrap();
        *state.print_ready.lock().unwrap() = Some(PrintSlot {
            token: "token-1".into(),
            notify: None,
            target: Some(PrintTarget {
                path: path.clone(),
                file_name: "file.pdf".into(),
                section: "dashboard".into(),
                landscape: false,
                account_id: "acc_test".into(),
            }),
        });
        state.cancel_pending_print();
        assert!(!path.exists());
        assert!(state.print_ready.lock().unwrap().is_none());
    }

    #[test]
    fn export_requires_unlocked_active_account() {
        let locked = test_state(true);
        assert_eq!(
            ensure_export_account(&locked, "acc_test").unwrap_err().code,
            "locked"
        );
        let unlocked = test_state(false);
        assert_eq!(
            ensure_export_account(&unlocked, "acc_test")
                .unwrap_err()
                .code,
            "no_account"
        );
    }

    #[test]
    fn file_names_are_sanitized_and_unique() {
        let dir = std::env::temp_dir().join(format!("cit-pdf-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let stem = sanitize_file_part("كشف الدرجات - خريف 2027/26 - 2026-12-28");
        assert!(!stem.contains('/'));
        assert!(stem.contains("2027 26"));
        let first = unique_path(&dir, &stem);
        std::fs::write(&first, b"%PDF-1.4").unwrap();
        let second = unique_path(&dir, &stem);
        assert_ne!(first, second);
        assert!(second.to_string_lossy().contains("(2)"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
