//! Pure reminder schedule computation shared by the Android alarm scheduler.
//!
//! Android schedules alarms ahead of time (instead of polling every 30 s while
//! the app is alive), so this module expands the cached timetable and exam
//! dates into concrete one-shot reminder times. Notification texts are kept
//! generic (no course names, grades, rooms or student data) so they are safe
//! on the lock screen.

#![cfg_attr(not(target_os = "android"), allow(dead_code))]

use std::collections::HashSet;

use chrono::{Datelike, Duration as ChronoDuration, Local, NaiveDateTime, TimeZone, Timelike};
use serde::Serialize;

use cit_core::models::{Exam, Timetable};
use cit_core::parsers::util::parse_dmy;
use cit_core::service::CachedData;
use cit_core::study::{arabic_weekday, cell_time_range};

use crate::reminders::RemindersSettings;

/// How many days ahead alarms are scheduled. Background refresh keeps this
/// window rolling forward.
pub const HORIZON_DAYS: i64 = 14;
/// Notify this many minutes before a lecture starts.
pub const LECTURE_LEAD_MINUTES: i64 = 10;

pub const CHANNEL_REMINDERS: &str = "cit_reminders";
pub const CHANNEL_UPDATES: &str = "cit_updates";

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ScheduledReminder {
    pub id: i32,
    /// Unix epoch milliseconds.
    pub at: i64,
    pub channel: &'static str,
    pub title: String,
    pub body: String,
}

/// One notification returned from a background pass to the Android worker.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct NotificationPayload {
    pub id: i32,
    pub channel: &'static str,
    pub title: String,
    pub body: String,
}

/// Stable positive 31-bit id derived from a string key (FNV-1a).
pub fn stable_id(key: &str) -> i32 {
    let mut hash: u32 = 0x811c_9dc5;
    for byte in key.bytes() {
        hash ^= u32::from(byte);
        hash = hash.wrapping_mul(0x0100_0193);
    }
    ((hash % 1_000_000_000) + 1000) as i32
}

fn epoch_millis(local: NaiveDateTime) -> i64 {
    Local
        .from_local_datetime(&local)
        .earliest()
        .map(|dt| dt.timestamp_millis())
        .unwrap_or_else(|| local.and_utc().timestamp_millis())
}

/// Build the reminder alarms for the next [`HORIZON_DAYS`] days.
pub fn compute_schedule(
    cached: Option<&CachedData>,
    settings: &RemindersSettings,
    now: NaiveDateTime,
) -> Vec<ScheduledReminder> {
    if !settings.enabled {
        return Vec::new();
    }
    let Some(cached) = cached else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    if settings.lectures {
        if let Some(timetable) = cached.timetable.as_ref() {
            schedule_lectures(timetable, now, &mut seen, &mut out);
        }
    }
    if settings.exams {
        if let Some(exams) = cached.exams.as_ref() {
            schedule_exams(&exams.exams, now, &mut seen, &mut out);
        }
    }
    out.sort_by_key(|r| r.at);
    out
}

fn schedule_lectures(
    timetable: &Timetable,
    now: NaiveDateTime,
    seen: &mut HashSet<String>,
    out: &mut Vec<ScheduledReminder>,
) {
    if timetable.slots.is_empty() || timetable.days.is_empty() {
        return;
    }
    let today = now.date();
    for offset in 0..HORIZON_DAYS {
        let Some(date) = today.checked_add_signed(ChronoDuration::days(offset)) else {
            continue;
        };
        let weekday = date.weekday();
        for (day_index, day) in timetable.days.iter().enumerate() {
            if arabic_weekday(&day.day) != Some(weekday) {
                continue;
            }
            for (cell_index, cell) in day.cells.iter().enumerate() {
                if !cell.entries.iter().any(|e| !e.course.trim().is_empty()) {
                    continue;
                }
                let Some((start, _end)) =
                    cell_time_range(&timetable.slots, cell.start_slot, cell.span)
                else {
                    continue;
                };
                let Some(start_dt) = date.and_hms_opt(start.hour(), start.minute(), 0) else {
                    continue;
                };
                let remind_at = start_dt - ChronoDuration::minutes(LECTURE_LEAD_MINUTES);
                if remind_at <= now {
                    continue;
                }
                let key = format!(
                    "lecture:{}:{:02}:{:02}:{}:{}",
                    date.format("%Y-%m-%d"),
                    start.hour(),
                    start.minute(),
                    day_index,
                    cell_index
                );
                if !seen.insert(key.clone()) {
                    continue;
                }
                out.push(ScheduledReminder {
                    id: stable_id(&key),
                    at: epoch_millis(remind_at),
                    channel: CHANNEL_REMINDERS,
                    title: "تذكير بمحاضرة".to_string(),
                    body: "تبدأ محاضرة بعد عشر دقائق. افتح التطبيق للاطلاع على التفاصيل.".to_string(),
                });
            }
        }
    }
}

fn schedule_exams(
    exams: &[Exam],
    now: NaiveDateTime,
    seen: &mut HashSet<String>,
    out: &mut Vec<ScheduledReminder>,
) {
    let today = now.date();
    let Some(horizon_end) = today.checked_add_signed(ChronoDuration::days(HORIZON_DAYS + 1)) else {
        return;
    };
    for (index, exam) in exams.iter().enumerate() {
        let Some(date) = exam.date.as_deref().and_then(parse_dmy) else {
            continue;
        };
        if date < today || date > horizon_end {
            continue;
        }
        let code = exam.course_code.trim();
        let tag = if code.is_empty() {
            index.to_string()
        } else {
            code.to_string()
        };
        if let Some(eve) = date.pred_opt().and_then(|d| d.and_hms_opt(18, 0, 0)) {
            if eve > now {
                let key = format!("exam:{}:eve:{}", date.format("%Y-%m-%d"), tag);
                if seen.insert(key.clone()) {
                    out.push(ScheduledReminder {
                        id: stable_id(&key),
                        at: epoch_millis(eve),
                        channel: CHANNEL_REMINDERS,
                        title: "امتحان غداً".to_string(),
                        body: "لديك امتحان غداً. افتح التطبيق للاطلاع على التفاصيل.".to_string(),
                    });
                }
            }
        }
        if let Some(morning) = date.and_hms_opt(7, 0, 0) {
            if morning > now {
                let key = format!("exam:{}:am:{}", date.format("%Y-%m-%d"), tag);
                if seen.insert(key.clone()) {
                    out.push(ScheduledReminder {
                        id: stable_id(&key),
                        at: epoch_millis(morning),
                        channel: CHANNEL_REMINDERS,
                        title: "امتحان اليوم".to_string(),
                        body: "لديك امتحان اليوم. بالتوفيق!".to_string(),
                    });
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;
    use cit_core::models::{ExamSchedule, TimetableCell, TimetableDay, TimetableEntry};

    fn timetable() -> Timetable {
        Timetable {
            term: String::new(),
            student_name: String::new(),
            student_id: String::new(),
            slots: vec!["08:00 - 09:00".into()],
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
        }
    }

    #[test]
    fn disabled_or_empty_settings_produce_no_schedule() {
        let cached = CachedData::default();
        let default = RemindersSettings::default();
        let now = NaiveDate::from_ymd_opt(2026, 1, 2)
            .unwrap()
            .and_hms_opt(12, 0, 0)
            .unwrap();
        assert!(compute_schedule(Some(&cached), &default, now).is_empty());
        let enabled = RemindersSettings {
            enabled: true,
            ..Default::default()
        };
        assert!(compute_schedule(Some(&cached), &enabled, now).is_empty());
    }

    #[test]
    fn lectures_scheduled_ten_minutes_before_with_generic_text() {
        let cached = CachedData {
            timetable: Some(timetable()),
            ..Default::default()
        };
        let settings = RemindersSettings {
            enabled: true,
            exams: false,
            ..Default::default()
        };
        // Friday 2026-01-02 12:00 -> next Saturday is 2026-01-03.
        let now = NaiveDate::from_ymd_opt(2026, 1, 2)
            .unwrap()
            .and_hms_opt(12, 0, 0)
            .unwrap();
        let events = compute_schedule(Some(&cached), &settings, now);
        assert!(!events.is_empty());
        let first = &events[0];
        assert_eq!(first.title, "تذكير بمحاضرة");
        assert!(!first.body.contains("رياضيات"));
        assert!(!first.body.contains("قاعة"));
        let first_dt = Local
            .timestamp_millis_opt(first.at)
            .single()
            .unwrap()
            .naive_local();
        assert_eq!(
            first_dt.date(),
            NaiveDate::from_ymd_opt(2026, 1, 3).unwrap()
        );
        assert_eq!(
            first_dt.time(),
            chrono::NaiveTime::from_hms_opt(7, 50, 0).unwrap()
        );
        // Events beyond the horizon are not included (two Saturdays in 14 days).
        assert_eq!(events.len(), 2);
    }

    #[test]
    fn exams_scheduled_evening_before_and_morning_of() {
        let cached = CachedData {
            exams: Some(ExamSchedule {
                exams: vec![Exam {
                    date: Some("04/01/2026".into()),
                    course_code: "C1".into(),
                    course_name: "رياضيات".into(),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        let settings = RemindersSettings {
            enabled: true,
            lectures: false,
            ..Default::default()
        };
        // 2026-01-02 12:00, exam on 2026-01-04.
        let now = NaiveDate::from_ymd_opt(2026, 1, 2)
            .unwrap()
            .and_hms_opt(12, 0, 0)
            .unwrap();
        let events = compute_schedule(Some(&cached), &settings, now);
        assert_eq!(events.len(), 2);
        let eve = Local
            .timestamp_millis_opt(events[0].at)
            .single()
            .unwrap()
            .naive_local();
        let am = Local
            .timestamp_millis_opt(events[1].at)
            .single()
            .unwrap()
            .naive_local();
        assert_eq!(
            eve,
            NaiveDate::from_ymd_opt(2026, 1, 3)
                .unwrap()
                .and_hms_opt(18, 0, 0)
                .unwrap()
        );
        assert_eq!(
            am,
            NaiveDate::from_ymd_opt(2026, 1, 4)
                .unwrap()
                .and_hms_opt(7, 0, 0)
                .unwrap()
        );
        assert_eq!(events[0].title, "امتحان غداً");
        assert_eq!(events[1].title, "امتحان اليوم");
        assert!(!events[0].body.contains("رياضيات"));
    }

    #[test]
    fn ids_are_stable_and_positive() {
        let a = stable_id("lecture:2026-01-03:08:00:0:0");
        let b = stable_id("lecture:2026-01-03:08:00:0:0");
        let c = stable_id("exam:2026-01-04:am:C1");
        assert_eq!(a, b);
        assert_ne!(a, c);
        assert!(a > 0 && c > 0);
    }
}
