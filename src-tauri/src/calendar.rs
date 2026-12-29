//! Export the timetable and exam schedule as `.ics` calendar files.
//!
//! Files are written to the same `Documents\CIT Student` folder used for PDFs
//! and never overwrite an existing export (a ` (2)` suffix is added instead).

use chrono::{Local, Utc};
use serde::Serialize;
use tauri::AppHandle;

use cit_core::ics::{exams_ics, timetable_ics, write_unique_ics};

use crate::error::AppError;
use crate::pdf::exports_dir;
use crate::state::AppState;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CalendarExportResult {
    pub kind: String,
    pub path: String,
    pub file_name: String,
    /// Number of events written (lectures or exams).
    pub events: usize,
}

/// Export `kind` (`"timetable"` or `"exams"`) from the cached data.
pub fn export_calendar(
    app: &AppHandle,
    state: &AppState,
    kind: &str,
) -> Result<CalendarExportResult, AppError> {
    let (kind, stem, contents, events) = match kind {
        "timetable" => {
            let startup = state.cit.startup_state()?;
            let cached = startup.cached.unwrap_or_default();
            let timetable = cached.timetable.as_ref().ok_or_else(|| {
                AppError::new(
                    "no_data",
                    "جدول المحاضرات غير متوفر محلياً. حدّث البيانات أولاً.",
                )
            })?;
            let today = Local::now().date_naive();
            let ics = timetable_ics(timetable, today, Utc::now());
            let events = ics.matches("BEGIN:VEVENT").count();
            if events == 0 {
                return Err(AppError::new(
                    "no_data",
                    "لا توجد محاضرات في الجدول لتصديرها.",
                ));
            }
            ("timetable", "جدول المحاضرات".to_string(), ics, events)
        }
        "exams" => {
            let startup = state.cit.startup_state()?;
            let cached = startup.cached.unwrap_or_default();
            let exams = cached.exams.as_ref().ok_or_else(|| {
                AppError::new(
                    "no_data",
                    "جدول الامتحانات غير متوفر محلياً. حدّث البيانات أولاً.",
                )
            })?;
            let today = Local::now().date_naive();
            let ics = exams_ics(exams, today, Utc::now());
            let events = ics.matches("BEGIN:VEVENT").count();
            if events == 0 {
                return Err(AppError::new("no_data", "لا توجد امتحانات قادمة لتصديرها."));
            }
            ("exams", "مواعيد الامتحانات".to_string(), ics, events)
        }
        _ => {
            return Err(AppError::new(
                "invalid_input",
                "نوع التقويم المطلوب غير معروف.",
            ))
        }
    };

    let dir = exports_dir(app);
    let path = write_unique_ics(&dir, &stem, &contents)?;
    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    Ok(CalendarExportResult {
        kind: kind.to_string(),
        path: path.to_string_lossy().to_string(),
        file_name,
        events,
    })
}
