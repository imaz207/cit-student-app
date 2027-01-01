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
/// Per-account notification baselines. The pre-P1 global keys
/// (`reminders.baseline.sections` / `reminders.baseline.announcement`) are
/// intentionally ignored so switching accounts seeds each account's own
/// baseline silently instead of reusing another account's state.
pub(crate) fn sections_baseline_key(account_id: &str) -> String {
    format!("reminders.baseline.sections.{account_id}")
}

pub(crate) fn announcement_baseline_key(account_id: &str) -> String {
    format!("reminders.baseline.announcement.{account_id}")
}

/// Remove all notification baselines belonging to an account (used when the
/// account is forgotten).
pub(crate) fn clear_account_baselines(store: &Store, account_id: &str) {
    let _ = store.meta_delete(&sections_baseline_key(account_id));
    let _ = store.meta_delete(&announcement_baseline_key(account_id));
}

/// The account currently selected for background sync, only if it still
/// exists.
pub(crate) fn active_account_id(store: &Store) -> Option<String> {
    let account_id = store.last_account_id().ok().flatten()?;
    store
        .get_account(&account_id)
        .ok()
        .flatten()
        .map(|_| account_id)
}
/// Time of the last successful background/manual sync.
pub(crate) const LAST_SYNC_KEY: &str = "reminders.lastSyncAt";
/// Time of the last sync attempt (successful or not).
pub(crate) const LAST_ATTEMPT_KEY: &str = "reminders.lastAttemptAt";
/// Consecutive failed background sync cycles.
pub(crate) const FAILURE_COUNT_KEY: &str = "reminders.syncFailureCount";
/// Earliest time the next background sync may run.
pub(crate) const NEXT_ATTEMPT_KEY: &str = "reminders.nextAttemptAt";
/// Background portal + announcements sync interval.
pub(crate) const SYNC_INTERVAL_SECS: i64 = 3600;
/// Retry backoff base (first failure) and cap for background syncs.
pub(crate) const BACKOFF_BASE_SECS: i64 = 60;
pub(crate) const BACKOFF_CAP_SECS: i64 = 6 * 3600;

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

fn meta_i64(store: &Store, key: &str) -> Option<i64> {
    store
        .meta_get(key)
        .ok()
        .flatten()
        .and_then(|v| v.parse::<i64>().ok())
}

/// Uniform random value in `[0, 1]` from the OS RNG (via UUID v4).
fn jitter_unit() -> f64 {
    let bytes = uuid::Uuid::new_v4().into_bytes();
    let raw = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
    f64::from(raw) / f64::from(u32::MAX)
}

/// Exponential retry delay with equal jitter: the nominal delay doubles per
/// consecutive failure (base 60s, capped at 6h) and is returned in
/// `[nominal/2, nominal]` so retries spread out without ever being earlier
/// than half the backoff.
pub(crate) fn backoff_delay_secs(failures: u32, jitter: f64) -> i64 {
    let exponent = failures.max(1).saturating_sub(1).min(20);
    let nominal = BACKOFF_BASE_SECS
        .saturating_mul(1i64 << exponent)
        .min(BACKOFF_CAP_SECS);
    let jitter = jitter.clamp(0.0, 1.0);
    let half = nominal / 2;
    half + ((nominal - half) as f64 * jitter).floor() as i64
}

fn baseline_missing(store: &Store, account_id: &str) -> bool {
    store
        .meta_get(&announcement_baseline_key(account_id))
        .ok()
        .flatten()
        .is_none()
        || store
            .meta_get(&sections_baseline_key(account_id))
            .ok()
            .flatten()
            .is_none()
}

/// Whether a persisted failed-sync retry is still waiting for its slot.
pub(crate) fn retry_pending(store: &Store, now: i64) -> bool {
    meta_i64(store, NEXT_ATTEMPT_KEY).is_some_and(|next| next > now)
}

/// Whether a background sync is due, honouring the persisted retry backoff.
/// Shared by the Windows loop and the Android WorkManager worker.
pub(crate) fn sync_due(store: &Store, now: i64) -> bool {
    if retry_pending(store, now) {
        return false;
    }
    let Some(account_id) = active_account_id(store) else {
        return false;
    };
    if baseline_missing(store, &account_id) {
        return true;
    }
    let last_sync = meta_i64(store, LAST_SYNC_KEY).unwrap_or(0);
    now.saturating_sub(last_sync) >= SYNC_INTERVAL_SECS
}

/// Persist that a sync cycle is starting. Kept separate from `lastSyncAt`,
/// which only records successful syncs.
pub(crate) fn note_sync_attempt(store: &Store, now: i64) {
    let _ = store.meta_set(LAST_ATTEMPT_KEY, &now.to_string());
}

/// Persist a successful sync cycle and clear any retry state.
pub(crate) fn note_sync_success(store: &Store, now: i64) {
    let _ = store.meta_set(LAST_SYNC_KEY, &now.to_string());
    let _ = store.meta_delete(FAILURE_COUNT_KEY);
    let _ = store.meta_delete(NEXT_ATTEMPT_KEY);
}

/// Clear retry state without recording a sync (used after explicit manual
/// syncs and when the user re-authenticates).
pub(crate) fn reset_sync_backoff(store: &Store) {
    let _ = store.meta_delete(FAILURE_COUNT_KEY);
    let _ = store.meta_delete(NEXT_ATTEMPT_KEY);
}

/// Persist a failed sync cycle, incrementing the consecutive failure count
/// and scheduling the next attempt with exponential backoff + jitter.
pub(crate) fn note_sync_failure(store: &Store, now: i64) -> i64 {
    let previous = meta_i64(store, FAILURE_COUNT_KEY).unwrap_or(0).max(0) as u32;
    let failures = previous.saturating_add(1);
    let delay = backoff_delay_secs(failures, jitter_unit());
    let next = now.saturating_add(delay);
    let _ = store.meta_set(FAILURE_COUNT_KEY, &failures.to_string());
    let _ = store.meta_set(NEXT_ATTEMPT_KEY, &next.to_string());
    delay
}

/// Record the result of an explicit (foreground/manual) sync. Manual syncs
/// always clear prior retry state; a failed manual attempt starts a fresh
/// backoff sequence instead of piling onto old background failures.
pub(crate) fn note_manual_sync_result(store: &Store, now: i64, success: bool) {
    note_sync_attempt(store, now);
    reset_sync_backoff(store);
    if success {
        note_sync_success(store, now);
    } else {
        note_sync_failure(store, now);
    }
}

pub(crate) fn sync_report_succeeded(report: &cit_core::sync::SyncReport) -> bool {
    report.error.is_none()
}

/// A portal sync result counts as success when there is no fatal error.
/// `Ok(None)` (no remembered account) is not a failure to retry.
pub(crate) fn portal_sync_succeeded(
    result: &Result<Option<cit_core::sync::SyncReport>, CoreError>,
) -> bool {
    match result {
        Ok(Some(report)) => sync_report_succeeded(report),
        Ok(None) => true,
        Err(_) => false,
    }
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
    if sync_due(&store, now) {
        note_sync_attempt(&store, now);
        let ok = background_sync(app, &state, &settings).await;
        let finished = now_unix();
        if ok {
            note_sync_success(&store, finished);
        } else {
            note_sync_failure(&store, finished);
        }
    }
    local_checks(app, &state, &settings);
}

/// Runs one background sync cycle; returns whether both the portal sync and
/// announcements sync completed without fatal errors.
#[cfg(not(target_os = "android"))]
async fn background_sync(app: &AppHandle, state: &AppState, settings: &RemindersSettings) -> bool {
    let store = &state.cit.store;

    // ---- portal sync + change detection
    let (account_id, baseline_raw, portal_result) = {
        let _guard = crate::state::sync_lock().lock().await;
        // An account can be forgotten/logged out between ticks.
        let Some(account_id) = active_account_id(store) else {
            return true;
        };
        let baseline_raw = store
            .meta_get(&sections_baseline_key(&account_id))
            .ok()
            .flatten();
        // Failures are reported inside the sync report; cached data stays intact.
        let result = state.cit.sync_last(None).await;
        (account_id, baseline_raw, result)
    };
    let portal_ok = portal_sync_succeeded(&portal_result);
    if !portal_ok {
        return false;
    }
    let after = section_hashes(store, &account_id);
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
        let _ = store.meta_set_if_account_exists(
            &account_id,
            &sections_baseline_key(&account_id),
            &json,
        );
    }

    // ---- announcements sync + new announcement detection
    let baseline_ann = store
        .meta_get(&announcement_baseline_key(&account_id))
        .ok()
        .flatten()
        .and_then(|v| v.parse::<i64>().ok());
    let sync_result = {
        let _guard = crate::state::announcements_lock().lock().await;
        state.announcements.sync().await
    };
    let announcements_ok = match sync_result {
        Ok(result) => {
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
            let _ = store.meta_set_if_account_exists(
                &account_id,
                &announcement_baseline_key(&account_id),
                &max_id.to_string(),
            );
            true
        }
        Err(_) => false,
    };
    portal_ok && announcements_ok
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

pub(crate) fn section_hashes(store: &Store, account_id: &str) -> HashMap<String, String> {
    let mut out = HashMap::new();
    let Ok(snapshots) = store.get_all_snapshots(account_id) else {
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
    use cit_core::store::AccountRecord;

    fn seed_account(store: &Store, account_id: &str) {
        let now = cit_core::now_unix();
        store
            .upsert_account(&AccountRecord {
                account_id: account_id.to_string(),
                student_id: account_id.to_string(),
                display_name: account_id.to_string(),
                department: None,
                term: None,
                created_at: now,
                last_used_at: now,
            })
            .unwrap();
        store.set_last_account_id(account_id).unwrap();
    }

    fn mark_baselines(store: &Store, account_id: &str) {
        store
            .meta_set(&sections_baseline_key(account_id), "{}")
            .unwrap();
        store
            .meta_set(&announcement_baseline_key(account_id), "1")
            .unwrap();
    }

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

    #[test]
    fn sync_backoff_is_exponential_capped_and_jittered() {
        assert_eq!(backoff_delay_secs(1, 0.0), BACKOFF_BASE_SECS / 2);
        assert_eq!(backoff_delay_secs(1, 1.0), BACKOFF_BASE_SECS);
        assert_eq!(backoff_delay_secs(2, 0.0), BACKOFF_BASE_SECS);
        assert_eq!(backoff_delay_secs(2, 1.0), BACKOFF_BASE_SECS * 2);
        let mid = backoff_delay_secs(1, 0.5);
        assert!((BACKOFF_BASE_SECS / 2..=BACKOFF_BASE_SECS).contains(&mid));
        // Huge failure counts are capped at 6h (equal jitter: [3h, 6h]).
        assert_eq!(
            backoff_delay_secs(100, 0.0),
            BACKOFF_CAP_SECS / 2,
            "lower bound at cap"
        );
        assert_eq!(backoff_delay_secs(100, 1.0), BACKOFF_CAP_SECS);
        assert_eq!(
            backoff_delay_secs(0, 0.5),
            backoff_delay_secs(1, 0.5),
            "zero failures behaves like the first failure"
        );
    }

    #[test]
    fn sync_retry_state_is_persistent_and_separate_from_last_success() {
        let store = Store::open_in_memory().unwrap();
        const ACCOUNT_ID: &str = "acc_1111111111111111";
        seed_account(&store, ACCOUNT_ID);
        // Both baselines present -> interval-based scheduling.
        mark_baselines(&store, ACCOUNT_ID);
        let t0 = 1_000_000;
        assert!(sync_due(&store, t0)); // never synced
        note_sync_attempt(&store, t0);
        assert_eq!(meta_i64(&store, LAST_ATTEMPT_KEY), Some(t0));
        assert_eq!(meta_i64(&store, LAST_SYNC_KEY), None);

        // Failure records the attempt time + next retry, never last success.
        let delay = note_sync_failure(&store, t0 + 5);
        assert!((BACKOFF_BASE_SECS / 2..=BACKOFF_BASE_SECS).contains(&delay));
        assert_eq!(meta_i64(&store, LAST_SYNC_KEY), None);
        assert_eq!(meta_i64(&store, FAILURE_COUNT_KEY), Some(1));
        let next = meta_i64(&store, NEXT_ATTEMPT_KEY).unwrap();
        assert_eq!(next, t0 + 5 + delay);
        assert!(retry_pending(&store, next - 1));
        assert!(!sync_due(&store, next - 1));
        assert!(sync_due(&store, next));

        // A second consecutive failure doubles the nominal window.
        let delay2 = note_sync_failure(&store, next);
        assert!((BACKOFF_BASE_SECS..=BACKOFF_BASE_SECS * 2).contains(&delay2));
        assert_eq!(meta_i64(&store, FAILURE_COUNT_KEY), Some(2));

        // Success records last_sync separately and clears the retry state.
        note_sync_attempt(&store, next + 10);
        let ok_at = next + 20;
        note_sync_success(&store, ok_at);
        assert_eq!(meta_i64(&store, LAST_SYNC_KEY), Some(ok_at));
        assert_eq!(meta_i64(&store, LAST_ATTEMPT_KEY), Some(next + 10));
        assert_eq!(meta_i64(&store, FAILURE_COUNT_KEY), None);
        assert_eq!(meta_i64(&store, NEXT_ATTEMPT_KEY), None);
        assert!(!sync_due(&store, ok_at + SYNC_INTERVAL_SECS - 1));
        assert!(sync_due(&store, ok_at + SYNC_INTERVAL_SECS));

        // Persisted state survives a fresh Store handle on the same database.
        let path =
            std::env::temp_dir().join(format!("cit-reminders-backoff-{}.db", uuid::Uuid::new_v4()));
        {
            let disk = Store::open(&path).unwrap();
            seed_account(&disk, ACCOUNT_ID);
            mark_baselines(&disk, ACCOUNT_ID);
            note_sync_failure(&disk, 5_000);
        }
        let reopened = Store::open(&path).unwrap();
        assert_eq!(meta_i64(&reopened, FAILURE_COUNT_KEY), Some(1));
        assert!(meta_i64(&reopened, NEXT_ATTEMPT_KEY).is_some());
        assert!(!sync_due(&reopened, 5_010));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn manual_sync_resets_prior_backoff() {
        let store = Store::open_in_memory().unwrap();
        const ACCOUNT_ID: &str = "acc_2222222222222222";
        seed_account(&store, ACCOUNT_ID);
        mark_baselines(&store, ACCOUNT_ID);
        let t0 = 2_000_000;
        note_sync_failure(&store, t0);
        note_sync_failure(&store, t0 + 10);
        note_sync_failure(&store, t0 + 20);
        assert_eq!(meta_i64(&store, FAILURE_COUNT_KEY), Some(3));
        assert!(retry_pending(&store, t0 + 30));

        // A successful manual sync clears retry state even while blocked.
        note_manual_sync_result(&store, t0 + 30, true);
        assert_eq!(meta_i64(&store, FAILURE_COUNT_KEY), None);
        assert_eq!(meta_i64(&store, NEXT_ATTEMPT_KEY), None);
        assert_eq!(meta_i64(&store, LAST_SYNC_KEY), Some(t0 + 30));
        assert_eq!(meta_i64(&store, LAST_ATTEMPT_KEY), Some(t0 + 30));
        assert!(!retry_pending(&store, t0 + 30));

        // A failed manual sync clears old failures, then records a fresh first
        // failure (nominal 60s backoff, not the old third-failure 240s).
        note_sync_failure(&store, t0 + 30);
        note_sync_failure(&store, t0 + 40);
        note_sync_failure(&store, t0 + 50);
        assert_eq!(meta_i64(&store, FAILURE_COUNT_KEY), Some(3));
        let manual_fail_at = t0 + 100;
        note_manual_sync_result(&store, manual_fail_at, false);
        assert_eq!(meta_i64(&store, LAST_ATTEMPT_KEY), Some(manual_fail_at));
        assert_eq!(meta_i64(&store, FAILURE_COUNT_KEY), Some(1));
        let delay = meta_i64(&store, NEXT_ATTEMPT_KEY).unwrap() - manual_fail_at;
        assert!((BACKOFF_BASE_SECS / 2..=BACKOFF_BASE_SECS).contains(&delay));

        note_manual_sync_result(&store, t0 + 200, true);
        assert_eq!(meta_i64(&store, FAILURE_COUNT_KEY), None);
        assert_eq!(meta_i64(&store, NEXT_ATTEMPT_KEY), None);
        assert_eq!(meta_i64(&store, LAST_SYNC_KEY), Some(t0 + 200));
    }

    #[test]
    fn notification_baselines_are_isolated_per_account() {
        let store = Store::open_in_memory().unwrap();
        const A: &str = "acc_aaaaaaaaaaaaaaaa";
        const B: &str = "acc_bbbbbbbbbbbbbbbb";
        seed_account(&store, A);
        // Seed B as a second saved account without selecting it yet.
        let now = cit_core::now_unix();
        store
            .upsert_account(&AccountRecord {
                account_id: B.to_string(),
                student_id: B.to_string(),
                display_name: B.to_string(),
                department: None,
                term: None,
                created_at: now,
                last_used_at: now,
            })
            .unwrap();
        store.set_last_account_id(A).unwrap();

        store
            .meta_set(&sections_baseline_key(A), r#"{"dashboard":"ha"}"#)
            .unwrap();
        store.meta_set(&announcement_baseline_key(A), "10").unwrap();
        assert!(!baseline_missing(&store, A));
        assert!(baseline_missing(&store, B));

        // Save snapshots for both accounts; hashes never leak across accounts.
        store
            .save_snapshot(A, "timetable", "{}", 1, now, "ha")
            .unwrap();
        store.save_snapshot(B, "exams", "{}", 1, now, "hb").unwrap();
        let hashes_a = section_hashes(&store, A);
        let hashes_b = section_hashes(&store, B);
        assert_eq!(hashes_a.get("timetable").map(String::as_str), Some("ha"));
        assert!(!hashes_a.contains_key("exams"));
        assert_eq!(hashes_b.get("exams").map(String::as_str), Some("hb"));
        assert!(!hashes_b.contains_key("timetable"));

        // Switching to B: its missing baseline makes a sync due even though A
        // just synced; switching back restores A's independent state.
        note_sync_success(&store, 1_000_000);
        assert!(!sync_due(&store, 1_000_010));
        store.set_last_account_id(B).unwrap();
        assert!(sync_due(&store, 1_000_010));
        mark_baselines(&store, B);
        store
            .meta_set(&sections_baseline_key(B), r#"{"exams":"hb2"}"#)
            .unwrap();
        store.meta_set(&announcement_baseline_key(B), "25").unwrap();
        // A's keys are untouched by B's update.
        assert_eq!(
            store
                .meta_get(&sections_baseline_key(A))
                .unwrap()
                .as_deref(),
            Some(r#"{"dashboard":"ha"}"#)
        );
        assert_eq!(
            store
                .meta_get(&announcement_baseline_key(A))
                .unwrap()
                .as_deref(),
            Some("10")
        );
        assert!(!sync_due(&store, 1_000_010));

        // Legacy global keys must not affect per-account baselines.
        store.meta_set("reminders.baseline.sections", "{}").unwrap();
        store
            .meta_set("reminders.baseline.announcement", "999")
            .unwrap();
        assert_eq!(
            store
                .meta_get(&announcement_baseline_key(B))
                .unwrap()
                .as_deref(),
            Some("25")
        );

        // Clearing B's baselines leaves A's intact.
        clear_account_baselines(&store, B);
        assert!(baseline_missing(&store, B));
        assert!(!baseline_missing(&store, A));

        // With no selected account background sync is never due.
        store.clear_last_account_id().unwrap();
        assert!(!sync_due(&store, 9_999_999));
    }

    #[test]
    fn guarded_baseline_write_does_not_resurrect_deleted_account_state() {
        let store = Store::open_in_memory().unwrap();
        const A: &str = "acc_cccccccccccccccc";
        seed_account(&store, A);
        store.remove_account(A).unwrap();
        let wrote = store
            .meta_set_if_account_exists(A, &sections_baseline_key(A), "{}")
            .unwrap();
        assert!(!wrote);
        assert!(store.meta_get(&sections_baseline_key(A)).unwrap().is_none());
    }
}
