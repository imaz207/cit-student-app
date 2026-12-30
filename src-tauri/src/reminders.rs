//! Optional Windows reminders and background refresh (off by default).
//!
//! Everything here is opt-in from Settings:
//! - lecture reminders ~10 minutes before a class from the cached timetable;
//! - exam reminders the evening before (from 18:00) and the morning of the
//!   exam (from 07:00) — exams have no time, so reminders are date-based;
//! - a notification for newly published college announcements;
//! - generic notifications when grades / schedule / courses change;
//! - an hourly background sync while the app is running.
//!
//! Notifications never include grades, student names or IDs. While the app is
//! PIN-locked nothing is checked and nothing is sent. The first background run
//! seeds baselines silently so existing data never triggers a burst of
//! notifications.

#![cfg_attr(target_os = "android", allow(dead_code, unused_imports))]

use std::collections::HashMap;
use std::sync::atomic::Ordering;
use std::time::Duration;

use chrono::{Datelike, Local, NaiveDate, Timelike};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};
#[cfg(not(target_os = "android"))]
use tauri_plugin_notification::NotificationExt;

use cit_core::error::CoreError;
use cit_core::models::Timetable;
use cit_core::now_unix;
use cit_core::parsers::util::parse_dmy;
use cit_core::store::Store;
use cit_core::study::{arabic_weekday, cell_time_range};

use crate::state::AppState;

pub const REMINDERS_SETTINGS_KEY: &str = "reminders.settings";
const SENT_KEY: &str = "reminders.sent";
pub(crate) const BASELINE_SECTIONS_KEY: &str = "reminders.baseline.sections";
pub(crate) const BASELINE_ANNOUNCEMENT_KEY: &str = "reminders.baseline.announcement";
pub(crate) const LAST_SYNC_KEY: &str = "reminders.lastSyncAt";
/// Background portal + announcements sync interval.
pub(crate) const SYNC_INTERVAL_SECS: i64 = 3600;

/// How often local (offline) checks run.
const TICK: Duration = Duration::from_secs(30);
/// Dedupe keys older than this are pruned.
const SENT_RETENTION_SECS: i64 = 30 * 24 * 3600;
/// Notify this many minutes before a lecture starts.
const LECTURE_LEAD_MINUTES: i64 = 10;
/// Delay before the first tick so the main window finishes starting.
const STARTUP_DELAY: Duration = Duration::from_secs(8);

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct RemindersSettings {
    pub enabled: bool,
    pub lectures: bool,
    pub exams: bool,
    pub announcements: bool,
    pub changes: bool,
    pub autostart: bool,
}

impl Default for RemindersSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            lectures: true,
            exams: true,
            announcements: true,
            changes: true,
            autostart: false,
        }
    }
}

impl RemindersSettings {
    /// Autostart only makes sense while reminders/background are enabled.
    fn normalized(mut self) -> Self {
        if !self.enabled {
            self.autostart = false;
        }
        self
    }
}

pub fn load_settings(store: &Store) -> RemindersSettings {
    store
        .get_setting_json::<RemindersSettings>(REMINDERS_SETTINGS_KEY)
        .ok()
        .flatten()
        .unwrap_or_default()
        .normalized()
}

pub fn save_settings(
    store: &Store,
    settings: &RemindersSettings,
) -> Result<RemindersSettings, CoreError> {
    let clean = settings.clone().normalized();
    store.set_setting_json(REMINDERS_SETTINGS_KEY, &clean)?;
    Ok(clean)
}

#[cfg(not(target_os = "android"))]
fn notify(app: &AppHandle, title: &str, body: &str) {
    let _ = app.notification().builder().title(title).body(body).show();
}

fn load_sent(store: &Store) -> HashMap<String, i64> {
    store
        .get_setting_json(SENT_KEY)
        .ok()
        .flatten()
        .unwrap_or_default()
}

fn save_sent(store: &Store, mut sent: HashMap<String, i64>, now: i64) {
    sent.retain(|_, ts| now.saturating_sub(*ts) < SENT_RETENTION_SECS);
    let _ = store.set_setting_json(SENT_KEY, &sent);
}

/// Record a dedupe key; returns `true` only the first time.
fn mark_once(sent: &mut HashMap<String, i64>, key: String, now: i64) -> bool {
    match sent.entry(key) {
        std::collections::hash_map::Entry::Vacant(entry) => {
            entry.insert(now);
            true
        }
        std::collections::hash_map::Entry::Occupied(_) => false,
    }
}

#[cfg(not(target_os = "android"))]
/// Start the background loop (called once at app startup).
pub fn spawn_loop(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(STARTUP_DELAY).await;
        loop {
            run_tick(&app).await;
            tokio::time::sleep(TICK).await;
        }
    });
}

#[cfg(not(target_os = "android"))]
/// One iteration: optional hourly network sync, then local checks.
pub async fn run_tick(app: &AppHandle) {
    let state = app.state::<AppState>();
    if state.locked.load(Ordering::SeqCst) {
        return;
    }
    let store = state.cit.store.clone();
    let settings = load_settings(&store);
    if !settings.enabled {
        return;
    }

    let now = now_unix();
    let last_sync = store
        .meta_get(LAST_SYNC_KEY)
        .ok()
        .flatten()
        .and_then(|v| v.parse::<i64>().ok())
        .unwrap_or(0);
    let baseline_missing = store
        .meta_get(BASELINE_ANNOUNCEMENT_KEY)
        .ok()
        .flatten()
        .is_none()
        || store
            .meta_get(BASELINE_SECTIONS_KEY)
            .ok()
            .flatten()
            .is_none();
    if baseline_missing || now.saturating_sub(last_sync) >= SYNC_INTERVAL_SECS {
        background_sync(app, &state, &settings).await;
        let _ = store.meta_set(LAST_SYNC_KEY, &now.to_string());
    }
    local_checks(app, &state, &settings);
}

#[cfg(not(target_os = "android"))]
async fn background_sync(app: &AppHandle, state: &AppState, settings: &RemindersSettings) {
    let store = &state.cit.store;

    // ---- portal sync + change detection
    let baseline_raw = store.meta_get(BASELINE_SECTIONS_KEY).ok().flatten();
    {
        let _guard = crate::state::sync_lock().lock().await;
        // Failures are reported inside the sync report; cached data stays intact.
        let _ = state.cit.sync_last(None).await;
    }
    let after = section_hashes(store);
    match baseline_raw.and_then(|s| serde_json::from_str::<HashMap<String, String>>(&s).ok()) {
        Some(before) if settings.changes => {
            for (section, title, body) in CHANGE_MESSAGES {
                if let (Some(old), Some(new)) = (before.get(section), after.get(section)) {
                    if old != new {
                        notify(app, title, body);
                    }
                }
            }
        }
        // First run (or change alerts disabled): seed silently, never notify
        // for existing data.
        _ => {}
    }
    if let Ok(json) = serde_json::to_string(&after) {
        let _ = store.meta_set(BASELINE_SECTIONS_KEY, &json);
    }

    // ---- announcements sync + new announcement detection
    let baseline_ann = store
        .meta_get(BASELINE_ANNOUNCEMENT_KEY)
        .ok()
        .flatten()
        .and_then(|v| v.parse::<i64>().ok());
    let sync_result = {
        let _guard = crate::state::announcements_lock().lock().await;
        state.announcements.sync().await
    };
    if let Ok(result) = sync_result {
        let max_id = result.items.iter().map(|a| a.id).max().unwrap_or(0);
        if let Some(base) = baseline_ann {
            if settings.announcements {
                let mut fresh: Vec<_> = result.items.iter().filter(|a| a.id > base).collect();
                fresh.sort_by_key(|a| a.id);
                for _a in fresh.into_iter().take(3) {
                    notify(
                        app,
                        "إعلان جديد من الكلية",
                        "نُشر إعلان جديد. افتح التطبيق للاطلاع على التفاصيل.",
                    );
                }
            }
        }
        if max_id > 0 {
            let _ = store.meta_set(BASELINE_ANNOUNCEMENT_KEY, &max_id.to_string());
        }
    }
}

/// Generic notification texts: never include grades, names or IDs.
pub(crate) const CHANGE_MESSAGES: [(&str, &str, &str); 5] = [
    (
        "transcript",
        "تحديث في كشف الدرجات",
        "توجد تحديثات جديدة في كشف الدرجات. افتح التطبيق للاطلاع.",
    ),
    (
        "result",
        "تحديث في نتيجة الفصل",
        "توجد تحديثات جديدة في نتيجة الفصل. افتح التطبيق للاطلاع.",
    ),
    (
        "courses",
        "تحديث في بيانات المقررات",
        "توجد تحديثات جديدة في المقررات أو الحضور. افتح التطبيق للاطلاع.",
    ),
    (
        "exams",
        "تحديث في جدول الامتحانات",
        "توجد تحديثات جديدة في مواعيد الامتحانات. افتح التطبيق للاطلاع.",
    ),
    (
        "timetable",
        "تحديث في جدول المحاضرات",
        "توجد تحديثات جديدة في جدول المحاضرات. افتح التطبيق للاطلاع.",
    ),
];

pub(crate) fn section_hashes(store: &Store) -> HashMap<String, String> {
    let mut out = HashMap::new();
    let Ok(Some(account_id)) = store.last_account_id() else {
        return out;
    };
    let Ok(snapshots) = store.get_all_snapshots(&account_id) else {
        return out;
    };
    for snap in snapshots {
        if CHANGE_MESSAGES.iter().any(|(s, _, _)| *s == snap.section) {
            out.insert(snap.section, snap.content_hash);
        }
    }
    out
}

#[cfg(not(target_os = "android"))]
fn local_checks(app: &AppHandle, state: &AppState, settings: &RemindersSettings) {
    let store = &state.cit.store;
    let Ok(startup) = state.cit.startup_state() else {
        return;
    };
    let Some(cached) = startup.cached else {
        return;
    };

    let now_local = Local::now();
    let now = now_local.naive_local();
    let today = now.date();
    let now_ts = now_unix();

    let mut sent = load_sent(store);
    let mut changed = false;

    if settings.lectures {
        if let Some(timetable) = cached.timetable.as_ref() {
            changed |= check_lectures(app, timetable, now, &mut sent, now_ts);
        }
    }
    if settings.exams {
        if let Some(exams) = cached.exams.as_ref() {
            changed |= check_exams(app, &exams.exams, today, now, &mut sent, now_ts);
        }
    }

    if changed {
        save_sent(store, sent, now_ts);
    }
}

#[cfg(not(target_os = "android"))]
/// Lecture reminder check (exposed for unit tests through `lectures_due`).
fn lectures_due(
    timetable: &Timetable,
    now: chrono::NaiveDateTime,
) -> Vec<(String, String, String)> {
    // (dedupe_key, course, detail)
    let mut out = Vec::new();
    let date = now.date();
    let time = now.time();
    let Some(day) = timetable
        .days
        .iter()
        .find(|d| arabic_weekday(&d.day) == Some(now.weekday()))
    else {
        return out;
    };
    for cell in &day.cells {
        let Some((start, _end)) = cell_time_range(&timetable.slots, cell.start_slot, cell.span)
        else {
            continue;
        };
        let minutes = (start - time).num_minutes();
        if !(0..=LECTURE_LEAD_MINUTES).contains(&minutes) {
            continue;
        }
        for entry in &cell.entries {
            let course = entry.course.trim();
            if course.is_empty() {
                continue;
            }
            let key = format!(
                "lecture:{}:{}:{}",
                date.format("%Y-%m-%d"),
                start.format("%H:%M"),
                course
            );
            let place = entry
                .group_room
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(|s| format!(" — {s}"))
                .unwrap_or_default();
            let detail = format!("تبدأ الساعة {}{}", start.format("%H:%M"), place);
            out.push((key, course.to_string(), detail));
        }
    }
    out
}

#[cfg(not(target_os = "android"))]
fn check_lectures(
    app: &AppHandle,
    timetable: &Timetable,
    now: chrono::NaiveDateTime,
    sent: &mut HashMap<String, i64>,
    now_ts: i64,
) -> bool {
    let mut changed = false;
    for (key, _course, _detail) in lectures_due(timetable, now) {
        if mark_once(sent, key, now_ts) {
            notify(
                app,
                "تذكير بمحاضرة",
                "تبدأ محاضرة بعد عشر دقائق. افتح التطبيق للاطلاع على التفاصيل.",
            );
            changed = true;
        }
    }
    changed
}

#[cfg(not(target_os = "android"))]
fn check_exams(
    app: &AppHandle,
    exams: &[cit_core::models::Exam],
    today: NaiveDate,
    now: chrono::NaiveDateTime,
    sent: &mut HashMap<String, i64>,
    now_ts: i64,
) -> bool {
    let mut changed = false;
    let hour = now.hour();
    for exam in exams {
        let Some(date) = exam.date.as_deref().and_then(parse_dmy) else {
            continue;
        };
        let days_left = (date - today).num_days();
        if !(0..=1).contains(&days_left) {
            continue;
        }
        let code = exam.course_code.trim();
        if days_left == 1 && hour >= 18 {
            let key = format!("exam:{}:eve:{}", date.format("%Y-%m-%d"), code);
            if mark_once(sent, key, now_ts) {
                notify(
                    app,
                    "امتحان غداً",
                    "لديك امتحان غداً. افتح التطبيق للاطلاع على التفاصيل.",
                );
                changed = true;
            }
        }
        if days_left == 0 && hour >= 7 {
            let key = format!("exam:{}:am:{}", date.format("%Y-%m-%d"), code);
            if mark_once(sent, key, now_ts) {
                notify(app, "امتحان اليوم", "لديك امتحان اليوم. بالتوفيق!");
                changed = true;
            }
        }
    }
    changed
}

#[cfg(not(target_os = "android"))]
/// Send a test notification (so the user can verify Windows notifications).
pub fn send_test(app: &AppHandle) {
    notify(
        app,
        "تطبيق الطالب — تجربة",
        "التنبيهات تعمل بنجاح. سنخبرك بالمحاضرات والامتحانات والإعلانات الجديدة.",
    );
}

#[cfg(all(test, not(target_os = "android")))]
mod tests {
    use super::*;
    use cit_core::models::{Exam, TimetableCell, TimetableDay, TimetableEntry};

    #[test]
    fn settings_default_off_and_autostart_requires_enabled() {
        let store = Store::open_in_memory().unwrap();
        let default = load_settings(&store);
        assert!(!default.enabled);
        assert!(!default.autostart);
        assert!(default.lectures && default.exams && default.announcements && default.changes);

        let saved = save_settings(
            &store,
            &RemindersSettings {
                enabled: false,
                autostart: true,
                ..Default::default()
            },
        )
        .unwrap();
        assert!(!saved.autostart); // cannot autostart while reminders are off

        let saved = save_settings(
            &store,
            &RemindersSettings {
                enabled: true,
                autostart: true,
                ..Default::default()
            },
        )
        .unwrap();
        assert!(saved.autostart);
        assert!(load_settings(&store).autostart);
    }

    #[test]
    fn dedupe_keys_are_one_shot_and_pruned() {
        let mut sent = HashMap::new();
        assert!(mark_once(&mut sent, "k".into(), 1000));
        assert!(!mark_once(&mut sent, "k".into(), 1001));
        sent.insert("old".into(), 0);
        let store = Store::open_in_memory().unwrap();
        save_sent(&store, sent, SENT_RETENTION_SECS + 10);
        let saved = load_sent(&store);
        assert!(saved.contains_key("k"));
        assert!(!saved.contains_key("old"));
    }

    #[test]
    fn lecture_due_within_ten_minutes_only() {
        let timetable = Timetable {
            slots: vec!["08:00 - 09:00".into(), "09:00 - 10:00".into()],
            days: vec![TimetableDay {
                day: "السبت".into(),
                cells: vec![TimetableCell {
                    start_slot: 0,
                    span: 1,
                    entries: vec![TimetableEntry {
                        course: "رياضيات".into(),
                        group_room: Some("قاعة 3".into()),
                        ..Default::default()
                    }],
                }],
            }],
            ..Default::default()
        };
        let sat = |h, m| {
            NaiveDate::from_ymd_opt(2026, 1, 3)
                .unwrap()
                .and_hms_opt(h, m, 0)
                .unwrap()
        };
        assert!(lectures_due(&timetable, sat(7, 45)).is_empty()); // 15 min before
        let due = lectures_due(&timetable, sat(7, 55));
        assert_eq!(due.len(), 1);
        assert_eq!(due[0].1, "رياضيات");
        assert!(due[0].2.contains("08:00"));
        assert!(due[0].2.contains("قاعة 3"));
        assert_eq!(lectures_due(&timetable, sat(8, 0)).len(), 1);
        assert!(lectures_due(&timetable, sat(8, 1)).is_empty()); // already started
        assert!(lectures_due(&timetable, sat(7, 55)).len() == 1);
        // Sunday is not in the timetable.
        let sun = NaiveDate::from_ymd_opt(2026, 1, 4)
            .unwrap()
            .and_hms_opt(7, 55, 0)
            .unwrap();
        assert!(lectures_due(&timetable, sun).is_empty());
    }

    #[test]
    fn exam_reminder_windows() {
        let exam = Exam {
            date: Some("04/01/2026".into()),
            course_code: "c1".into(),
            course_name: "رياضيات".into(),
            ..Default::default()
        };
        let exams = vec![exam];
        // We can't send real notifications without an AppHandle, so test the
        // date logic mirrored from `check_exams` through a tiny helper below.
        assert!(exam_due(&exams, NaiveDate::from_ymd_opt(2026, 1, 3).unwrap(), 17).is_empty());
        let eve = exam_due(&exams, NaiveDate::from_ymd_opt(2026, 1, 3).unwrap(), 18);
        assert_eq!(eve.len(), 1);
        assert_eq!(eve[0].0, "eve");
        let morning = exam_due(&exams, NaiveDate::from_ymd_opt(2026, 1, 4).unwrap(), 7);
        assert_eq!(morning.len(), 1);
        assert_eq!(morning[0].0, "am");
        assert!(exam_due(&exams, NaiveDate::from_ymd_opt(2026, 1, 4).unwrap(), 6).is_empty());
        assert!(exam_due(&exams, NaiveDate::from_ymd_opt(2026, 1, 5).unwrap(), 8).is_empty());
    }

    fn exam_due(
        exams: &[cit_core::models::Exam],
        today: NaiveDate,
        hour: u32,
    ) -> Vec<(&'static str, String)> {
        let mut out = Vec::new();
        for exam in exams {
            let Some(date) = exam.date.as_deref().and_then(parse_dmy) else {
                continue;
            };
            let days_left = (date - today).num_days();
            let code = exam.course_code.trim();
            if days_left == 1 && hour >= 18 {
                out.push((
                    "eve",
                    format!("exam:{}:eve:{}", date.format("%Y-%m-%d"), code),
                ));
            }
            if days_left == 0 && hour >= 7 {
                out.push((
                    "am",
                    format!("exam:{}:am:{}", date.format("%Y-%m-%d"), code),
                ));
            }
        }
        out
    }
}
