//! Minimal iCalendar (`.ics`) generation for the timetable and exam schedule.
//!
//! Output is UTF-8, CRLF-terminated and folded at 75 octets per RFC 5545.
//! Times are written as floating local times with `X-WR-TIMEZONE` set to
//! `Africa/Tripoli` so they display at the correct time in Windows Calendar,
//! Outlook and Google Calendar without shipping a VTIMEZONE block.

use chrono::{DateTime, Datelike, Duration, NaiveDate, Utc, Weekday};

use crate::error::CoreError;
use crate::models::{ExamSchedule, Timetable};
use crate::parsers::util::parse_dmy;
use crate::study::{arabic_weekday, cell_time_range};

/// Number of weekly occurrences exported for each lecture.
pub const LECTURE_REPEAT_COUNT: u32 = 16;

/// Escape a text value for an iCalendar content line.
pub fn escape_text(raw: &str) -> String {
    let mut cleaned = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '\r' | '\n' => cleaned.push(' '),
            c if c.is_control() && c != '\t' => cleaned.push(' '),
            c => cleaned.push(c),
        }
    }
    cleaned
        .replace('\\', "\\\\")
        .replace(';', "\\;")
        .replace(',', "\\,")
}

/// Fold a content line so no physical line exceeds 75 octets.
pub fn fold_line(line: &str) -> String {
    if line.len() <= 75 {
        return line.to_string();
    }
    let mut out = String::with_capacity(line.len() + line.len() / 60 * 3);
    let mut current = String::new();
    let mut bytes = 0usize;
    let mut first = true;
    for ch in line.chars() {
        let limit = if first { 75 } else { 74 }; // continuation lines start with a space
        let len = ch.len_utf8();
        if bytes + len > limit && !current.is_empty() {
            out.push_str(&current);
            out.push_str("\r\n ");
            current.clear();
            bytes = 0;
            first = false;
        }
        current.push(ch);
        bytes += len;
    }
    out.push_str(&current);
    out
}

struct IcsBuilder {
    lines: Vec<String>,
}

impl IcsBuilder {
    fn new(cal_name: &str) -> Self {
        Self {
            lines: vec![
                "BEGIN:VCALENDAR".into(),
                "VERSION:2.0".into(),
                "PRODID:-//CIT Student//CIT Student App//AR".into(),
                "CALSCALE:GREGORIAN".into(),
                "METHOD:PUBLISH".into(),
                "X-WR-TIMEZONE:Africa/Tripoli".into(),
                format!("X-WR-CALNAME:{}", escape_text(cal_name)),
            ],
        }
    }

    fn line(&mut self, line: impl Into<String>) {
        self.lines.push(line.into());
    }

    fn finish(mut self) -> String {
        self.lines.push("END:VCALENDAR".into());
        let mut out = String::new();
        for line in &self.lines {
            out.push_str(&fold_line(line));
            out.push_str("\r\n");
        }
        out
    }
}

fn stamp(dt: DateTime<Utc>) -> String {
    dt.format("%Y%m%dT%H%M%SZ").to_string()
}

/// Next date on or after `today` that falls on `weekday`.
fn next_date_for_weekday(today: NaiveDate, weekday: Weekday) -> NaiveDate {
    let delta = (i64::from(weekday.num_days_from_monday())
        - i64::from(today.weekday().num_days_from_monday()))
    .rem_euclid(7);
    today + Duration::days(delta)
}

/// Build a calendar with one weekly recurring event per timetable entry.
pub fn timetable_ics(
    timetable: &Timetable,
    today: NaiveDate,
    generated_at: DateTime<Utc>,
) -> String {
    let title = if timetable.term.trim().is_empty() {
        "جدول المحاضرات".to_string()
    } else {
        format!("جدول المحاضرات — {}", timetable.term.trim())
    };
    let mut ics = IcsBuilder::new(&title);
    let dtstamp = stamp(generated_at);

    for (day_idx, day) in timetable.days.iter().enumerate() {
        let Some(weekday) = arabic_weekday(&day.day) else {
            continue;
        };
        let first_date = next_date_for_weekday(today, weekday);
        for (cell_idx, cell) in day.cells.iter().enumerate() {
            let Some((start, end)) = cell_time_range(&timetable.slots, cell.start_slot, cell.span)
            else {
                continue;
            };
            for (entry_idx, entry) in cell.entries.iter().enumerate() {
                if entry.course.trim().is_empty() {
                    continue;
                }
                let start_dt = first_date.and_time(start);
                let summary = match entry.kind.as_deref().filter(|k| !k.trim().is_empty()) {
                    Some(kind) => format!("{} — {}", entry.course.trim(), kind.trim()),
                    None => entry.course.trim().to_string(),
                };
                let mut description_parts: Vec<String> = Vec::new();
                if !entry.details.is_empty() {
                    description_parts.push(entry.details.join(" | "));
                }
                ics.line("BEGIN:VEVENT");
                ics.line(format!(
                    "UID:cit-tt-{}-{}-{}-{}-{}@cit-student-app",
                    first_date.format("%Y%m%d"),
                    start.format("%H%M"),
                    day_idx,
                    cell_idx,
                    entry_idx
                ));
                ics.line(format!("DTSTAMP:{dtstamp}"));
                ics.line(format!("DTSTART:{}", start_dt.format("%Y%m%dT%H%M%S")));
                ics.line(format!(
                    "DTEND:{}",
                    first_date.and_time(end).format("%Y%m%dT%H%M%S")
                ));
                ics.line(format!("RRULE:FREQ=WEEKLY;COUNT={LECTURE_REPEAT_COUNT}"));
                ics.line(format!("SUMMARY:{}", escape_text(&summary)));
                if let Some(location) = entry.group_room.as_deref().filter(|s| !s.trim().is_empty())
                {
                    ics.line(format!("LOCATION:{}", escape_text(location.trim())));
                }
                if !description_parts.is_empty() {
                    ics.line(format!(
                        "DESCRIPTION:{}",
                        escape_text(&description_parts.join(" | "))
                    ));
                }
                ics.line("BEGIN:VALARM");
                ics.line("ACTION:DISPLAY");
                ics.line("DESCRIPTION:تذكير بالمحاضرة");
                ics.line("TRIGGER:-PT10M");
                ics.line("END:VALARM");
                ics.line("END:VEVENT");
            }
        }
    }
    ics.finish()
}

/// Build a calendar with one all-day event per upcoming exam.
pub fn exams_ics(schedule: &ExamSchedule, today: NaiveDate, generated_at: DateTime<Utc>) -> String {
    let title = if schedule.term.trim().is_empty() {
        "مواعيد الامتحانات".to_string()
    } else {
        format!("مواعيد الامتحانات — {}", schedule.term.trim())
    };
    let mut ics = IcsBuilder::new(&title);
    let dtstamp = stamp(generated_at);

    let mut exams: Vec<(NaiveDate, usize, &crate::models::Exam)> = schedule
        .exams
        .iter()
        .enumerate()
        .filter_map(|(i, exam)| {
            let date = parse_dmy(exam.date.as_deref()?)?;
            if date < today {
                return None;
            }
            Some((date, i, exam))
        })
        .collect();
    exams.sort_by_key(|(date, i, _)| (*date, *i));

    for (date, idx, exam) in exams {
        let name = exam.course_name.trim();
        let code = exam.course_code.trim();
        let summary = if code.is_empty() {
            format!("امتحان: {name}")
        } else {
            format!("امتحان: {name} ({code})")
        };
        ics.line("BEGIN:VEVENT");
        ics.line(format!(
            "UID:cit-exam-{}-{}@cit-student-app",
            date.format("%Y%m%d"),
            idx
        ));
        ics.line(format!("DTSTAMP:{dtstamp}"));
        ics.line(format!("DTSTART;VALUE=DATE:{}", date.format("%Y%m%d")));
        ics.line(format!(
            "DTEND;VALUE=DATE:{}",
            (date + Duration::days(1)).format("%Y%m%d")
        ));
        ics.line(format!("SUMMARY:{}", escape_text(&summary)));
        let mut desc = String::from("الموعد حسب جدول الكلية — راجع لوحة الإعلانات لأي تعديل.");
        if !schedule.term.trim().is_empty() {
            desc = format!("{} — {}", schedule.term.trim(), desc);
        }
        ics.line(format!("DESCRIPTION:{}", escape_text(&desc)));
        ics.line("BEGIN:VALARM");
        ics.line("ACTION:DISPLAY");
        ics.line("DESCRIPTION:تذكير بامتحان الغد");
        ics.line("TRIGGER:-P1D");
        ics.line("END:VALARM");
        ics.line("END:VEVENT");
    }
    ics.finish()
}

/// Validate and write an `.ics` file to `dir`, avoiding overwrites with `(2)`,
/// `(3)`… when needed. Returns the final path.
pub fn write_unique_ics(
    dir: &std::path::Path,
    file_stem: &str,
    contents: &str,
) -> Result<std::path::PathBuf, CoreError> {
    std::fs::create_dir_all(dir).map_err(CoreError::storage)?;
    let stem = sanitize_file_stem(file_stem);
    for n in 1..=999 {
        let name = if n == 1 {
            format!("{stem}.ics")
        } else {
            format!("{stem} ({n}).ics")
        };
        let path = dir.join(name);
        if path.exists() {
            continue;
        }
        std::fs::write(&path, contents.as_bytes()).map_err(CoreError::storage)?;
        return Ok(path);
    }
    Err(CoreError::Other("تعذر إنشاء اسم فريد لملف التقويم.".into()))
}

fn sanitize_file_stem(raw: &str) -> String {
    let out: String = raw
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => ' ',
            c if c.is_control() => ' ',
            c => c,
        })
        .collect();
    let trimmed = out.trim();
    if trimmed.is_empty() {
        "التقويم".to_string()
    } else {
        trimmed.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{Exam, TimetableCell, TimetableDay, TimetableEntry};
    use chrono::TimeZone;

    fn fixed_now() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 1, 1, 10, 0, 0).unwrap()
    }

    fn sample_timetable() -> Timetable {
        Timetable {
            term: "خريف 2025/2026".into(),
            slots: vec![
                "08:00 - 09:00".into(),
                "09:00 - 10:00".into(),
                "10:00 - 11:00".into(),
            ],
            days: vec![
                TimetableDay {
                    day: "السبت".into(),
                    cells: vec![TimetableCell {
                        start_slot: 0,
                        span: 2,
                        entries: vec![TimetableEntry {
                            course: "رياضيات, عامة".into(),
                            kind: Some("نظري".into()),
                            group_room: Some("قاعة 3؛ أ".into()),
                            details: vec!["مج 1".into(), "قاعة 3".into()],
                        }],
                    }],
                },
                TimetableDay {
                    day: "يوم مجهول".into(),
                    cells: vec![TimetableCell {
                        start_slot: 1,
                        span: 1,
                        entries: vec![TimetableEntry {
                            course: "لن يظهر".into(),
                            ..Default::default()
                        }],
                    }],
                },
            ],
            ..Default::default()
        }
    }

    #[test]
    fn folds_long_lines_without_breaking_utf8() {
        let line = format!("SUMMARY:{}", "ا".repeat(100));
        let folded = fold_line(&line);
        for physical in folded.split("\r\n") {
            assert!(physical.len() <= 75, "len {} > 75", physical.len());
        }
        // Unfolding restores the original exactly.
        let unfolded = folded.replace("\r\n ", "");
        assert_eq!(unfolded, line);
    }

    #[test]
    fn escapes_special_characters_and_control_chars() {
        assert_eq!(escape_text("a,b;c\\d\ne"), "a\\,b\\;c\\\\d e");
        let tt = sample_timetable();
        let today = NaiveDate::from_ymd_opt(2026, 1, 1).unwrap(); // Thursday
        let ics = timetable_ics(&tt, today, fixed_now());
        assert!(ics.contains("BEGIN:VCALENDAR\r\n"));
        assert!(ics.contains("X-WR-CALNAME:"));
        assert!(ics.contains("SUMMARY:رياضيات\\, عامة — نظري"));
        assert!(ics.contains("LOCATION:قاعة 3؛ أ"));
        assert!(ics.contains("RRULE:FREQ=WEEKLY;COUNT=16"));
        assert!(ics.contains("TRIGGER:-PT10M"));
        assert!(!ics.contains("يوم مجهول"));
        assert!(!ics.contains("لن يظهر"));
        // 2026-01-01 is Thursday; next Saturday is 2026-01-03.
        assert!(ics.contains("DTSTART:20260103T080000"));
        assert!(ics.contains("DTEND:20260103T100000"));
        assert!(ics.ends_with("END:VCALENDAR\r\n"));
    }

    #[test]
    fn exams_calendar_skips_past_and_invalid_dates() {
        let mut schedule = ExamSchedule {
            term: "خريف 2025/2026".into(),
            ..Default::default()
        };
        schedule.exams = vec![
            Exam {
                date: Some("01/01/2026".into()),
                course_code: "c1".into(),
                course_name: "قديم".into(),
                ..Default::default()
            },
            Exam {
                date: Some("03/01/2026".into()),
                course_code: "c2".into(),
                course_name: "رياضيات".into(),
                ..Default::default()
            },
            Exam {
                date: Some("bad-date".into()),
                course_code: "c3".into(),
                course_name: "تالف".into(),
                ..Default::default()
            },
            Exam {
                date: Some("05/01/2026".into()),
                course_code: "c4".into(),
                course_name: "فيزياء".into(),
                ..Default::default()
            },
        ];
        let today = NaiveDate::from_ymd_opt(2026, 1, 2).unwrap();
        let ics = exams_ics(&schedule, today, fixed_now());
        assert!(!ics.contains("قديم"));
        assert!(!ics.contains("تالف"));
        assert!(ics.contains("SUMMARY:امتحان: رياضيات (c2)"));
        assert!(ics.contains("DTSTART;VALUE=DATE:20260103"));
        assert!(ics.contains("DTEND;VALUE=DATE:20260104"));
        assert!(ics.contains("TRIGGER:-P1D"));
        let math_pos = ics.find("رياضيات").unwrap();
        let phys_pos = ics.find("فيزياء").unwrap();
        assert!(math_pos < phys_pos);
    }

    #[test]
    fn writes_unique_files() {
        let dir = tempfile::tempdir().unwrap();
        let p1 = write_unique_ics(dir.path(), "مواعيد: الامتحانات", "A").unwrap();
        let p2 = write_unique_ics(dir.path(), "مواعيد: الامتحانات", "B").unwrap();
        assert_ne!(p1, p2);
        assert_eq!(p1.file_name().unwrap(), "مواعيد  الامتحانات.ics");
        assert_eq!(p2.file_name().unwrap(), "مواعيد  الامتحانات (2).ics");
        assert_eq!(std::fs::read_to_string(&p2).unwrap(), "B");
    }
}
