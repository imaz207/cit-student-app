//! Academic helpers shared by the UI, the AI tools and notifications:
//!
//! - per-course absence evaluation against a user-defined threshold (default
//!   25%). A course is considered *deprived* only when its absence percentage
//!   is **strictly greater** than the threshold (`percent > threshold`).
//! - the "today" briefing (next lecture, next exam, closest absence risk).
//! - GPA trend and the "what-if" simulator.
//!
//! All calculations live here (in Rust) so the interface only renders facts.

use std::collections::{BTreeMap, HashMap};

use chrono::{Datelike, Duration, NaiveDateTime, NaiveTime, Weekday};
use serde::{Deserialize, Serialize};

use crate::error::CoreError;
use crate::models::{AttendanceStat, CoursesPage, Dashboard, ExamSchedule, Timetable, Transcript};
use crate::parsers::util::parse_dmy;
use crate::store::Store;

/// SQLite settings key for [`StudySettings`].
pub const STUDY_SETTINGS_KEY: &str = "study.settings";
pub const DEFAULT_ABSENCE_THRESHOLD: f64 = 25.0;
/// Fraction of the threshold after which a course is flagged as "near".
const NEAR_RATIO: f64 = 0.8;
const EPS: f64 = 1e-9;

// ------------------------------------------------------------- settings

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct StudySettings {
    /// Absence percentage above which a course is considered deprived.
    pub absence_threshold: f64,
}

impl Default for StudySettings {
    fn default() -> Self {
        Self {
            absence_threshold: DEFAULT_ABSENCE_THRESHOLD,
        }
    }
}

/// Validate and normalize a user-provided absence threshold.
///
/// Any value in `(0, 100]` is accepted (rounded to two decimals).
pub fn validate_threshold(value: f64) -> Result<f64, CoreError> {
    if !value.is_finite() || value <= 0.0 || value > 100.0 {
        return Err(CoreError::Other(
            "نسبة الحرمان يجب أن تكون رقماً أكبر من 0 ولا يتجاوز 100.".into(),
        ));
    }
    Ok((value * 100.0).round() / 100.0)
}

pub fn load_study_settings(store: &Store) -> Result<StudySettings, CoreError> {
    let stored: Option<StudySettings> = store.get_setting_json(STUDY_SETTINGS_KEY)?;
    Ok(match stored {
        Some(s) if validate_threshold(s.absence_threshold).is_ok() => StudySettings {
            absence_threshold: validate_threshold(s.absence_threshold)?,
        },
        _ => StudySettings::default(),
    })
}

pub fn save_study_settings(
    store: &Store,
    settings: &StudySettings,
) -> Result<StudySettings, CoreError> {
    let clean = StudySettings {
        absence_threshold: validate_threshold(settings.absence_threshold)?,
    };
    store.set_setting_json(STUDY_SETTINGS_KEY, &clean)?;
    Ok(clean)
}

// -------------------------------------------------------------- absence

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum AbsenceLevel {
    Safe,
    Near,
    Deprived,
    Unknown,
}

impl AbsenceLevel {
    fn severity(self) -> u8 {
        match self {
            AbsenceLevel::Deprived => 3,
            AbsenceLevel::Near => 2,
            AbsenceLevel::Safe => 1,
            AbsenceLevel::Unknown => 0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AbsenceStat {
    pub label: String,
    pub percent: Option<f64>,
    pub threshold: f64,
    /// Allowed absent hours at this threshold (`threshold% × registeredHours`).
    pub allowed_hours: Option<f64>,
    pub absent_hours: Option<u32>,
    /// Full hours still available before reaching the threshold (floored).
    pub remaining_hours: Option<f64>,
    pub level: AbsenceLevel,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CourseAbsence {
    pub key: String,
    pub code: String,
    pub name: String,
    pub level: AbsenceLevel,
    /// Highest percentage among the course's stats (for sorting).
    pub worst_percent: Option<f64>,
    pub stats: Vec<AbsenceStat>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AbsenceReport {
    pub threshold: f64,
    pub courses: Vec<CourseAbsence>,
    pub deprived_count: u32,
    pub near_count: u32,
    pub evaluated_count: u32,
    /// Informational overall absence (never used to declare deprivation).
    pub overall_percent: Option<f64>,
    pub overall_hours: Option<u32>,
}

fn evaluate_stat(stat: &AttendanceStat, threshold: f64) -> AbsenceStat {
    let percent = stat.percent.filter(|p| p.is_finite());
    let level = match percent {
        None => AbsenceLevel::Unknown,
        Some(p) if p > threshold + EPS => AbsenceLevel::Deprived,
        Some(p) if p >= threshold * NEAR_RATIO - EPS => AbsenceLevel::Near,
        Some(_) => AbsenceLevel::Safe,
    };
    let allowed_hours = stat
        .registered_hours
        .map(|h| (threshold / 100.0) * f64::from(h));
    let remaining_hours = allowed_hours.map(|allowed| {
        let absent = stat.absent.map(f64::from).unwrap_or(0.0);
        (allowed - absent).max(0.0).floor()
    });
    AbsenceStat {
        label: stat.label.clone(),
        percent,
        threshold,
        allowed_hours,
        absent_hours: stat.absent,
        remaining_hours,
        level,
    }
}

/// Evaluate absence for every registered course independently.
///
/// The rules are deliberately strict and transparent:
/// - `percent > threshold` → deprived (equality is **not** deprivation);
/// - `percent >= 80% of threshold` → near;
/// - each attendance stat (theory / practical) is evaluated on its own, and
///   the course takes the worst of its stats.
pub fn evaluate_absence(
    courses: &CoursesPage,
    dashboard: Option<&Dashboard>,
    threshold: f64,
) -> AbsenceReport {
    let mut evaluated_count = 0u32;
    let mut deprived_count = 0u32;
    let mut near_count = 0u32;
    let mut out = Vec::with_capacity(courses.courses.len());

    for course in &courses.courses {
        let stats: Vec<AbsenceStat> = course
            .attendance_stats
            .iter()
            .map(|s| evaluate_stat(s, threshold))
            .collect();
        let level = stats
            .iter()
            .map(|s| s.level)
            .max_by_key(|l| l.severity())
            .unwrap_or(AbsenceLevel::Unknown);
        let worst_percent = stats.iter().filter_map(|s| s.percent).reduce(f64::max);
        if stats.iter().any(|s| s.level != AbsenceLevel::Unknown) {
            evaluated_count += 1;
        }
        match level {
            AbsenceLevel::Deprived => deprived_count += 1,
            AbsenceLevel::Near => near_count += 1,
            _ => {}
        }
        out.push(CourseAbsence {
            key: course.key.clone(),
            code: course.code.clone(),
            name: course.name.clone(),
            level,
            worst_percent,
            stats,
        });
    }

    let metrics = dashboard.map(|d| &d.metrics_typed);
    AbsenceReport {
        threshold,
        courses: out,
        deprived_count,
        near_count,
        evaluated_count,
        overall_percent: metrics.and_then(|m| m.absence_percent),
        overall_hours: metrics.and_then(|m| m.absence_hours),
    }
}

/// Courses that need attention (deprived first, then near), sorted by their
/// worst percentage descending.
pub fn risky_courses(report: &AbsenceReport) -> Vec<CourseAbsence> {
    let mut risky: Vec<CourseAbsence> = report
        .courses
        .iter()
        .filter(|c| matches!(c.level, AbsenceLevel::Deprived | AbsenceLevel::Near))
        .cloned()
        .collect();
    risky.sort_by(|a, b| {
        b.level.severity().cmp(&a.level.severity()).then_with(|| {
            b.worst_percent
                .partial_cmp(&a.worst_percent)
                .unwrap_or(std::cmp::Ordering::Equal)
        })
    });
    risky
}

impl AbsenceReport {
    /// Worst course that is deprived or near (for the dashboard and briefing).
    pub fn closest_risk(&self) -> Option<&CourseAbsence> {
        self.courses
            .iter()
            .filter(|c| matches!(c.level, AbsenceLevel::Deprived | AbsenceLevel::Near))
            .max_by(|a, b| {
                a.level.severity().cmp(&b.level.severity()).then_with(|| {
                    a.worst_percent
                        .unwrap_or(0.0)
                        .partial_cmp(&b.worst_percent.unwrap_or(0.0))
                        .unwrap_or(std::cmp::Ordering::Equal)
                })
            })
    }
}

// ----------------------------------------------------------------- today

const MAX_SLOT_MINUTES_FALLBACK: i64 = 60;

/// Parse a single `HH:MM` time token.
pub fn parse_hm(token: &str) -> Option<NaiveTime> {
    let t = token.trim();
    let (h, m) = t.split_once(':')?;
    let h: u32 = h.trim().parse().ok()?;
    let m: u32 = m.trim().parse().ok()?;
    NaiveTime::from_hms_opt(h, m, 0)
}

fn split_slot(slot: &str) -> Vec<&str> {
    slot.split(['-', '–', '—'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect()
}

/// Start time of a slot label such as `08:30 - 09:30`.
pub fn slot_start(slot: &str) -> Option<NaiveTime> {
    split_slot(slot).first().and_then(|t| parse_hm(t))
}

/// End time of a slot label such as `08:30 - 09:30`.
pub fn slot_end(slot: &str) -> Option<NaiveTime> {
    let parts = split_slot(slot);
    if parts.len() >= 2 {
        parse_hm(parts[parts.len() - 1])
    } else {
        None
    }
}

/// Start/end of a timetable cell (using `start_slot` and `span`).
pub fn cell_time_range(
    slots: &[String],
    start_slot: usize,
    span: usize,
) -> Option<(NaiveTime, NaiveTime)> {
    let start = slot_start(slots.get(start_slot)?)?;
    let span = span.max(1);
    let end = if let Some(next) = slots.get(start_slot + span) {
        slot_start(next)
    } else if let Some(last) = slots.last() {
        slot_end(last)
            .or_else(|| slot_start(last).map(|t| t + Duration::minutes(MAX_SLOT_MINUTES_FALLBACK)))
    } else {
        None
    };
    let end = end?;
    if end <= start {
        return None;
    }
    Some((start, end))
}

pub fn arabic_weekday(name: &str) -> Option<Weekday> {
    let n = name.trim().trim_start_matches("ال").trim();
    match n {
        "سبت" | "السبت" => Some(Weekday::Sat),
        "أحد" | "احد" | "الأحد" => Some(Weekday::Sun),
        "اثنين" | "إثنين" | "الإثنين" | "الاثنين" => Some(Weekday::Mon),
        "ثلاثاء" | "الثلاثاء" => Some(Weekday::Tue),
        "أربعاء" | "اربعاء" | "الأربعاء" => Some(Weekday::Wed),
        "خميس" | "الخميس" => Some(Weekday::Thu),
        "جمعة" | "الجمعة" => Some(Weekday::Fri),
        _ => None,
    }
}

fn weekday_arabic(w: Weekday) -> &'static str {
    match w {
        Weekday::Sat => "السبت",
        Weekday::Sun => "الأحد",
        Weekday::Mon => "الإثنين",
        Weekday::Tue => "الثلاثاء",
        Weekday::Wed => "الأربعاء",
        Weekday::Thu => "الخميس",
        Weekday::Fri => "الجمعة",
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BriefingLecture {
    pub course: String,
    pub kind: Option<String>,
    pub location: Option<String>,
    /// `"ongoing"` or `"upcoming"`.
    pub state: String,
    pub start_time: String,
    pub end_time: String,
    /// Minutes until the start (upcoming) or until the end (ongoing).
    pub minutes: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BriefingExam {
    pub course_name: String,
    pub course_code: String,
    pub date_text: String,
    pub date_iso: String,
    pub days_left: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BriefingAbsence {
    pub course: String,
    pub percent: f64,
    pub threshold: f64,
    pub level: AbsenceLevel,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TodayBriefing {
    pub weekday: String,
    pub next_lecture: Option<BriefingLecture>,
    pub next_exam: Option<BriefingExam>,
    pub absence: Option<BriefingAbsence>,
}

/// Compute the "today" briefing from cached data and local wall-clock time.
pub fn today_briefing(
    now: NaiveDateTime,
    timetable: Option<&Timetable>,
    exams: Option<&ExamSchedule>,
    absence: Option<&AbsenceReport>,
) -> TodayBriefing {
    let today = now.date();
    let now_t = now.time();
    let weekday = now.weekday();

    // ---- next lecture today
    let mut next_lecture: Option<BriefingLecture> = None;
    if let Some(tt) = timetable {
        if let Some(day) = tt
            .days
            .iter()
            .find(|d| arabic_weekday(&d.day) == Some(weekday))
        {
            let mut cells: Vec<_> = day.cells.iter().collect();
            cells.sort_by_key(|c| c.start_slot);
            for cell in cells {
                let Some((start, end)) = cell_time_range(&tt.slots, cell.start_slot, cell.span)
                else {
                    continue;
                };
                for entry in &cell.entries {
                    if entry.course.trim().is_empty() {
                        continue;
                    }
                    let lecture = if now_t >= start && now_t < end {
                        BriefingLecture {
                            course: entry.course.clone(),
                            kind: entry.kind.clone(),
                            location: entry.group_room.clone(),
                            state: "ongoing".into(),
                            start_time: start.format("%H:%M").to_string(),
                            end_time: end.format("%H:%M").to_string(),
                            minutes: (end - now_t).num_minutes().max(0),
                        }
                    } else if start > now_t {
                        BriefingLecture {
                            course: entry.course.clone(),
                            kind: entry.kind.clone(),
                            location: entry.group_room.clone(),
                            state: "upcoming".into(),
                            start_time: start.format("%H:%M").to_string(),
                            end_time: end.format("%H:%M").to_string(),
                            minutes: (start - now_t).num_minutes().max(0),
                        }
                    } else {
                        continue;
                    };
                    let replace = match &next_lecture {
                        None => true,
                        Some(cur) => {
                            lecture.state == "ongoing" && cur.state != "ongoing"
                                || (lecture.state == cur.state && lecture.minutes < cur.minutes)
                        }
                    };
                    if replace {
                        next_lecture = Some(lecture);
                    }
                }
            }
        }
    }

    // ---- next exam
    let mut next_exam: Option<BriefingExam> = None;
    if let Some(schedule) = exams {
        for exam in &schedule.exams {
            let Some(raw) = exam.date.as_deref() else {
                continue;
            };
            let Some(date) = parse_dmy(raw) else {
                continue;
            };
            let days_left = (date - today).num_days();
            if days_left < 0 {
                continue;
            }
            let better = next_exam
                .as_ref()
                .map(|cur| days_left < cur.days_left)
                .unwrap_or(true);
            if better {
                next_exam = Some(BriefingExam {
                    course_name: exam.course_name.clone(),
                    course_code: exam.course_code.clone(),
                    date_text: raw.trim().to_string(),
                    date_iso: date.format("%Y-%m-%d").to_string(),
                    days_left,
                });
            }
        }
    }

    // ---- absence risk
    let absence = absence.and_then(|r| r.closest_risk()).and_then(|c| {
        let percent = c.worst_percent?;
        Some(BriefingAbsence {
            course: c.name.clone(),
            percent,
            threshold: absence
                .map(|r| r.threshold)
                .unwrap_or(DEFAULT_ABSENCE_THRESHOLD),
            level: c.level,
        })
    });

    TodayBriefing {
        weekday: weekday_arabic(weekday).to_string(),
        next_lecture,
        next_exam,
        absence,
    }
}

// ------------------------------------------------------------------- GPA

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GradeOption {
    pub value: f64,
    pub label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GpaPoint {
    pub term: String,
    pub gpa: Option<f64>,
    pub units: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GpaCourseOption {
    pub key: String,
    pub code: String,
    pub name: String,
    pub units: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GpaOverview {
    pub trend: Vec<GpaPoint>,
    pub cumulative_gpa: Option<f64>,
    pub cumulative_points: f64,
    pub cumulative_units: f64,
    /// Whether cumulative points/units are known well enough to project a
    /// simulated cumulative GPA.
    pub cumulative_available: bool,
    /// Explanation shown when `cumulative_available` is false.
    pub cumulative_note: Option<String>,
    pub current_courses: Vec<GpaCourseOption>,
    pub grade_scale: Vec<GradeOption>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GpaSelection {
    pub key: String,
    pub grade_value: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GpaSimulation {
    pub term_gpa: Option<f64>,
    pub cumulative_gpa: Option<f64>,
    pub term_units: f64,
    pub term_points: f64,
    pub projected_units: f64,
    pub projected_points: f64,
    /// False when the transcript lacks the baseline data needed to project
    /// the cumulative GPA; `cumulative_gpa`/projected totals are then unset.
    pub cumulative_available: bool,
    /// Explanation for why the cumulative projection is unavailable.
    pub cumulative_note: Option<String>,
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

fn term_totals(units: f64, points: f64) -> Option<f64> {
    if units > 0.0 {
        Some(round2(points / units))
    } else {
        None
    }
}

fn default_grade_scale() -> Vec<GradeOption> {
    [4.0, 3.5, 3.0, 2.5, 2.0, 1.5, 1.0, 0.5, 0.0]
        .into_iter()
        .map(|v| GradeOption {
            value: v,
            label: format!("{v:.1}"),
        })
        .collect()
}

/// Build the GPA trend, cumulative totals and available choices for the
/// what-if simulator from cached data.
pub fn gpa_overview(transcript: Option<&Transcript>, courses: Option<&CoursesPage>) -> GpaOverview {
    let mut trend = Vec::new();
    let mut cumulative_points = 0.0;
    let mut cumulative_units = 0.0;
    let mut scale_map: BTreeMap<i64, GradeOption> = BTreeMap::new();

    if let Some(tr) = transcript {
        for term in &tr.terms {
            let mut units = 0.0;
            let mut points = 0.0;
            for c in &term.courses {
                if let (Some(p), Some(u)) = (c.points, c.units) {
                    if u > 0.0 && p.is_finite() {
                        units += u;
                        points += p;
                    }
                }
                if let Some(v) = c
                    .grade_value
                    .filter(|v| v.is_finite() && *v >= 0.0 && *v <= 100.0)
                {
                    let key = (v * 1000.0).round() as i64;
                    let label = if c.grade.trim().is_empty() {
                        format!("{v}")
                    } else {
                        c.grade.trim().to_string()
                    };
                    scale_map
                        .entry(key)
                        .or_insert(GradeOption { value: v, label });
                }
            }
            if units > 0.0 {
                trend.push(GpaPoint {
                    term: term.name.clone(),
                    gpa: term_totals(units, points),
                    units,
                });
                cumulative_points += points;
                cumulative_units += units;
            }
        }
    }

    let (cumulative_gpa, final_units, final_points, cumulative_available, cumulative_note) =
        if cumulative_units > 0.0 {
            (
                term_totals(cumulative_units, cumulative_points),
                cumulative_units,
                cumulative_points,
                true,
                None,
            )
        } else if let Some(tr) = transcript {
            let final_gpa = tr.summary.final_gpa.filter(|v| v.is_finite() && *v >= 0.0);
            let completed_units = tr
                .summary
                .completed_units
                .filter(|v| v.is_finite() && *v >= 0.0);
            match (final_gpa, completed_units) {
                (Some(gpa), Some(units)) if units > 0.0 => {
                    // Summary-only fallback: preserve the baseline points
                    // instead of dropping them (gpa * completed units).
                    (
                        Some(gpa),
                        units,
                        gpa * units,
                        true,
                        None,
                    )
                }
                (Some(gpa), Some(units)) if units == 0.0 && gpa.abs() < 1e-9 => {
                    (Some(0.0), 0.0, 0.0, true, None)
                }
                (Some(gpa), _) => (
                    Some(gpa),
                    completed_units.unwrap_or(0.0),
                    0.0,
                    false,
                    Some(
                        "تعذّر حساب المعدل التراكمي المتوقع لعدم توفر الوحدات المكتملة في كشف الدرجات."
                            .into(),
                    ),
                ),
                (None, Some(units)) => (
                    None,
                    units,
                    0.0,
                    false,
                    Some(
                        "تعذّر حساب المعدل التراكمي المتوقع لعدم توفر المعدل التراكمي في كشف الدرجات."
                            .into(),
                    ),
                ),
                (None, None) => (
                    None,
                    0.0,
                    0.0,
                    false,
                    Some(
                        "تعذّر حساب المعدل التراكمي المتوقع لعدم توفر بيانات المعدل والوحدات في كشف الدرجات."
                            .into(),
                    ),
                ),
            }
        } else {
            (
                None,
                0.0,
                0.0,
                false,
                Some("تعذّر حساب المعدل التراكمي المتوقع لعدم توفر بيانات كشف الدرجات.".into()),
            )
        };

    let grade_scale: Vec<GradeOption> = if scale_map.len() >= 2 {
        let mut v: Vec<GradeOption> = scale_map.into_values().collect();
        v.sort_by(|a, b| {
            b.value
                .partial_cmp(&a.value)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        v.dedup_by(|a, b| (a.value - b.value).abs() < 1e-9);
        v
    } else {
        default_grade_scale()
    };

    let current_courses: Vec<GpaCourseOption> = courses
        .map(|p| {
            p.courses
                .iter()
                .filter_map(|c| {
                    let units = c.units.filter(|u| *u > 0)?;
                    Some(GpaCourseOption {
                        key: c.key.clone(),
                        code: c.code.clone(),
                        name: c.name.clone(),
                        units: f64::from(units),
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    GpaOverview {
        trend,
        cumulative_gpa,
        cumulative_points: final_points,
        cumulative_units: final_units,
        cumulative_available,
        cumulative_note,
        current_courses,
        grade_scale,
    }
}

/// Simulate expected term and cumulative GPA from hypothetical grades for the
/// current registered courses. Always marked as an estimate in the UI.
pub fn gpa_simulate(
    transcript: Option<&Transcript>,
    courses: Option<&CoursesPage>,
    selections: &[GpaSelection],
) -> Result<GpaSimulation, CoreError> {
    let overview = gpa_overview(transcript, courses);
    let known: HashMap<&str, f64> = overview
        .current_courses
        .iter()
        .map(|c| (c.key.as_str(), c.units))
        .collect();
    let mut chosen: HashMap<&str, f64> = HashMap::new();
    for sel in selections {
        if !sel.grade_value.is_finite() || !(0.0..=100.0).contains(&sel.grade_value) {
            return Err(CoreError::Other("قيمة التقدير المتوقع غير صالحة.".into()));
        }
        if known.contains_key(sel.key.as_str()) {
            chosen.insert(sel.key.as_str(), sel.grade_value);
        }
    }
    let mut term_units = 0.0;
    let mut term_points = 0.0;
    for (key, grade) in &chosen {
        if let Some(units) = known.get(key) {
            term_units += units;
            term_points += grade * units;
        }
    }
    let term_gpa = term_totals(term_units, term_points);
    if !overview.cumulative_available {
        return Ok(GpaSimulation {
            term_gpa,
            cumulative_gpa: None,
            term_units,
            term_points: round2(term_points),
            projected_units: 0.0,
            projected_points: 0.0,
            cumulative_available: false,
            cumulative_note: overview.cumulative_note.clone(),
        });
    }
    let projected_units = overview.cumulative_units + term_units;
    let projected_points = overview.cumulative_points + term_points;
    let cumulative_gpa = if projected_units > 0.0 {
        term_totals(projected_units, projected_points)
    } else {
        None
    };
    Ok(GpaSimulation {
        term_gpa,
        cumulative_gpa,
        term_units,
        term_points: round2(term_points),
        projected_units,
        projected_points: round2(projected_points),
        cumulative_available: true,
        cumulative_note: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{AttendanceStat, Course, Exam};
    use chrono::{NaiveDate, Timelike};

    fn stat(
        label: &str,
        percent: Option<f64>,
        registered: Option<u32>,
        absent: Option<u32>,
    ) -> AttendanceStat {
        AttendanceStat {
            label: label.into(),
            percent_text: percent
                .map(|p| format!("{p}%"))
                .unwrap_or_else(|| "—".into()),
            percent,
            registered_hours: registered,
            absent,
            ..Default::default()
        }
    }

    fn course(key: &str, name: &str, stats: Vec<AttendanceStat>) -> Course {
        Course {
            key: key.into(),
            code: format!("c{key}"),
            name: name.into(),
            attendance_stats: stats,
            ..Default::default()
        }
    }

    fn courses_page(list: Vec<Course>) -> CoursesPage {
        CoursesPage {
            courses: list,
            ..Default::default()
        }
    }

    #[test]
    fn threshold_is_strictly_greater_than() {
        let page = courses_page(vec![
            course(
                "a",
                "رياضيات",
                vec![stat("غياب النظري", Some(25.0), Some(28), Some(7))],
            ),
            course(
                "b",
                "فيزياء",
                vec![stat("غياب النظري", Some(25.01), Some(28), Some(8))],
            ),
            course(
                "c",
                "كيمياء",
                vec![stat("غياب النظري", Some(19.9), Some(100), Some(20))],
            ),
        ]);
        let r = evaluate_absence(&page, None, 25.0);
        assert_eq!(r.courses[0].level, AbsenceLevel::Near); // at the limit: not deprived
        assert_eq!(r.courses[1].level, AbsenceLevel::Deprived); // strictly above
        assert_eq!(r.courses[2].level, AbsenceLevel::Safe);
        assert_eq!(r.deprived_count, 1);
        assert_eq!(r.near_count, 1);
        assert_eq!(r.evaluated_count, 3);
    }

    #[test]
    fn deprivation_is_per_course_and_per_stat() {
        let page = courses_page(vec![
            course(
                "a",
                "رياضيات",
                vec![
                    stat("غياب النظري", Some(30.0), Some(20), Some(6)),
                    stat("غياب العملي", Some(5.0), Some(20), Some(1)),
                ],
            ),
            course(
                "b",
                "لغة عربية",
                vec![stat("غياب النظري", Some(10.0), Some(20), Some(2))],
            ),
        ]);
        let r = evaluate_absence(&page, None, 25.0);
        assert_eq!(r.courses[0].level, AbsenceLevel::Deprived);
        assert_eq!(r.courses[1].level, AbsenceLevel::Safe);
        assert_eq!(r.deprived_count, 1);
        // Only the theory stat is deprived.
        assert_eq!(r.courses[0].stats[0].level, AbsenceLevel::Deprived);
        assert_eq!(r.courses[0].stats[1].level, AbsenceLevel::Safe);
    }

    #[test]
    fn custom_threshold_and_remaining_hours() {
        let page = courses_page(vec![course(
            "a",
            "رياضيات",
            vec![stat("غياب النظري", Some(28.57), Some(28), Some(8))],
        )]);
        let r = evaluate_absence(&page, None, 50.0);
        assert_eq!(r.courses[0].level, AbsenceLevel::Safe);
        let s = &r.courses[0].stats[0];
        assert!((s.allowed_hours.unwrap() - 14.0).abs() < 1e-6);
        assert_eq!(s.remaining_hours, Some(6.0)); // 14 - 8

        // Lifting the threshold flips the same course back to "deprived".
        let r_deprived = evaluate_absence(&page, None, 28.0);
        assert_eq!(r_deprived.courses[0].level, AbsenceLevel::Deprived);
    }

    #[test]
    fn missing_percent_is_unknown_not_risky() {
        let page = courses_page(vec![course(
            "a",
            "رياضيات",
            vec![stat("غياب النظري", None, None, None)],
        )]);
        let r = evaluate_absence(&page, None, 25.0);
        assert_eq!(r.courses[0].level, AbsenceLevel::Unknown);
        assert_eq!(r.deprived_count, 0);
        assert!(r.closest_risk().is_none());
    }

    #[test]
    fn threshold_validation() {
        assert!(validate_threshold(25.0).is_ok());
        assert!(validate_threshold(0.1).is_ok());
        assert!(validate_threshold(100.0).is_ok());
        assert!(validate_threshold(0.0).is_err());
        assert!(validate_threshold(-5.0).is_err());
        assert!(validate_threshold(100.1).is_err());
        assert!(validate_threshold(f64::NAN).is_err());
    }

    #[test]
    fn settings_roundtrip_and_default() {
        let store = Store::open_in_memory().unwrap();
        assert_eq!(load_study_settings(&store).unwrap().absence_threshold, 25.0);
        let saved = save_study_settings(
            &store,
            &StudySettings {
                absence_threshold: 30.555,
            },
        )
        .unwrap();
        assert_eq!(saved.absence_threshold, 30.56);
        assert_eq!(
            load_study_settings(&store).unwrap().absence_threshold,
            30.56
        );
        assert!(save_study_settings(
            &store,
            &StudySettings {
                absence_threshold: 0.0
            }
        )
        .is_err());
    }

    #[test]
    fn slot_parsing() {
        assert_eq!(parse_hm("08:30").unwrap().hour(), 8);
        assert_eq!(slot_start("08:30 - 09:30").unwrap().minute(), 30);
        assert_eq!(slot_end("08:30 - 09:30").unwrap().hour(), 9);
        assert_eq!(slot_end("08:30 – 09:30").unwrap().hour(), 9);
        assert!(slot_start("bad").is_none());
    }

    #[test]
    fn today_picks_ongoing_then_upcoming_lecture() {
        use crate::models::{TimetableCell, TimetableDay, TimetableEntry};
        let tt = Timetable {
            slots: vec![
                "08:00 - 09:00".into(),
                "09:00 - 10:00".into(),
                "10:00 - 11:00".into(),
            ],
            days: vec![TimetableDay {
                day: "السبت".into(),
                cells: vec![
                    TimetableCell {
                        start_slot: 2,
                        span: 1,
                        entries: vec![TimetableEntry {
                            course: "رياضيات".into(),
                            kind: Some("نظري".into()),
                            group_room: Some("قاعة 3".into()),
                            ..Default::default()
                        }],
                    },
                    TimetableCell {
                        start_slot: 0,
                        span: 2,
                        entries: vec![TimetableEntry {
                            course: "فيزياء".into(),
                            kind: Some("عملي".into()),
                            group_room: None,
                            ..Default::default()
                        }],
                    },
                ],
            }],
            ..Default::default()
        };
        // Saturday 2026-01-03 09:30 → physics (08:00-10:00) is ongoing.
        let now = NaiveDate::from_ymd_opt(2026, 1, 3)
            .unwrap()
            .and_hms_opt(9, 30, 0)
            .unwrap();
        let b = today_briefing(now, Some(&tt), None, None);
        assert_eq!(b.weekday, "السبت");
        let lec = b.next_lecture.unwrap();
        assert_eq!(lec.course, "فيزياء");
        assert_eq!(lec.state, "ongoing");
        assert_eq!(lec.start_time, "08:00");
        assert_eq!(lec.end_time, "10:00");
        assert_eq!(lec.minutes, 30);

        // Same day 09:59 → next is still physics ongoing; at 10:00 → maths upcoming.
        let at10 = NaiveDate::from_ymd_opt(2026, 1, 3)
            .unwrap()
            .and_hms_opt(10, 0, 0)
            .unwrap();
        let b2 = today_briefing(at10, Some(&tt), None, None);
        let lec2 = b2.next_lecture.unwrap();
        assert_eq!(lec2.course, "رياضيات");
        assert_eq!(lec2.state, "ongoing");
        assert_eq!(lec2.minutes, 60);

        // Before the day starts, the first lecture is upcoming.
        let early = NaiveDate::from_ymd_opt(2026, 1, 3)
            .unwrap()
            .and_hms_opt(7, 30, 0)
            .unwrap();
        let b3 = today_briefing(early, Some(&tt), None, None);
        let lec3 = b3.next_lecture.unwrap();
        assert_eq!(lec3.course, "فيزياء");
        assert_eq!(lec3.state, "upcoming");
        assert_eq!(lec3.minutes, 30);
    }

    #[test]
    fn today_picks_next_exam_and_absence_risk() {
        let mut exams = ExamSchedule::default();
        exams.exams.push(Exam {
            date: Some("01/01/2026".into()),
            course_code: "c1".into(),
            course_name: "قديم".into(),
            ..Default::default()
        });
        exams.exams.push(Exam {
            date: Some("05/01/2026".into()),
            course_code: "c2".into(),
            course_name: "رياضيات".into(),
            ..Default::default()
        });
        exams.exams.push(Exam {
            date: Some("03/01/2026".into()),
            course_code: "c3".into(),
            course_name: "فيزياء".into(),
            ..Default::default()
        });
        let page = courses_page(vec![course(
            "a",
            "رياضيات",
            vec![stat("غياب النظري", Some(26.0), Some(100), Some(26))],
        )]);
        let report = evaluate_absence(&page, None, 25.0);
        let now = NaiveDate::from_ymd_opt(2026, 1, 3)
            .unwrap()
            .and_hms_opt(8, 0, 0)
            .unwrap();
        let b = today_briefing(now, None, Some(&exams), Some(&report));
        let ex = b.next_exam.unwrap();
        assert_eq!(ex.course_name, "فيزياء");
        assert_eq!(ex.days_left, 0);
        assert_eq!(ex.date_iso, "2026-01-03");
        let ab = b.absence.unwrap();
        assert_eq!(ab.course, "رياضيات");
        assert_eq!(ab.level, AbsenceLevel::Deprived);
    }

    fn sample_transcript() -> Transcript {
        use crate::models::{TranscriptCourse, TranscriptSummary, TranscriptTerm};
        Transcript {
            summary: TranscriptSummary::default(),
            terms: vec![
                TranscriptTerm {
                    name: "خريف 2024".into(),
                    courses: vec![
                        TranscriptCourse {
                            code: "c1".into(),
                            name: "أ".into(),
                            units: Some(3.0),
                            grade: "3.0".into(),
                            grade_value: Some(3.0),
                            points: Some(9.0),
                            ..Default::default()
                        },
                        TranscriptCourse {
                            code: "c2".into(),
                            name: "ب".into(),
                            units: Some(3.0),
                            grade: "4.0".into(),
                            grade_value: Some(4.0),
                            points: Some(12.0),
                            ..Default::default()
                        },
                    ],
                    note: None,
                },
                TranscriptTerm {
                    name: "ربيع 2025".into(),
                    courses: vec![TranscriptCourse {
                        code: "c3".into(),
                        name: "ج".into(),
                        units: Some(2.0),
                        grade: "2.0".into(),
                        grade_value: Some(2.0),
                        points: Some(4.0),
                        ..Default::default()
                    }],
                    note: None,
                },
            ],
            ..Default::default()
        }
    }

    #[test]
    fn gpa_trend_and_simulation() {
        let tr = sample_transcript();
        let page = courses_page(vec![
            Course {
                key: "c9".into(),
                code: "c9".into(),
                name: "مقرر حالي".into(),
                units: Some(3),
                ..Default::default()
            },
            Course {
                key: "c10".into(),
                code: "c10".into(),
                name: "بدون وحدات".into(),
                units: None,
                ..Default::default()
            },
        ]);
        let ov = gpa_overview(Some(&tr), Some(&page));
        assert_eq!(ov.trend.len(), 2);
        assert_eq!(ov.trend[0].gpa, Some(3.5)); // 21 / 6
        assert_eq!(ov.trend[1].gpa, Some(2.0)); // 4 / 2
        assert_eq!(ov.cumulative_gpa, Some(3.13)); // 25 / 8 = 3.125 → 3.13
        assert_eq!(ov.cumulative_units, 8.0);
        assert_eq!(ov.current_courses.len(), 1);
        assert_eq!(ov.current_courses[0].units, 3.0);
        assert!(ov
            .grade_scale
            .iter()
            .any(|g| g.value == 4.0 && g.label == "4.0"));

        let sim = gpa_simulate(
            Some(&tr),
            Some(&page),
            &[GpaSelection {
                key: "c9".into(),
                grade_value: 4.0,
            }],
        )
        .unwrap();
        assert!(ov.cumulative_available);
        assert!(ov.cumulative_note.is_none());
        assert_eq!(sim.term_units, 3.0);
        assert_eq!(sim.term_gpa, Some(4.0));
        // (25 + 12) / (8 + 3) = 3.3636
        assert_eq!(sim.cumulative_gpa, Some(3.36));
        assert_eq!(sim.projected_units, 11.0);
        assert!(sim.cumulative_available);
        assert!(sim.cumulative_note.is_none());

        // Fractional slider/typed grades (0–100) are accepted.
        let frac = gpa_simulate(
            Some(&tr),
            Some(&page),
            &[GpaSelection {
                key: "c9".into(),
                grade_value: 73.5,
            }],
        )
        .unwrap();
        assert_eq!(frac.term_units, 3.0);
        assert_eq!(frac.term_points, 220.5);
        assert_eq!(frac.term_gpa, Some(73.5));
        // Boundary values 0 and 100 are valid.
        let zero = gpa_simulate(
            Some(&tr),
            Some(&page),
            &[GpaSelection {
                key: "c9".into(),
                grade_value: 0.0,
            }],
        )
        .unwrap();
        assert_eq!(zero.term_gpa, Some(0.0));
        let full = gpa_simulate(
            Some(&tr),
            Some(&page),
            &[GpaSelection {
                key: "c9".into(),
                grade_value: 100.0,
            }],
        )
        .unwrap();
        assert_eq!(full.term_gpa, Some(100.0));

        // Unknown keys are ignored; invalid grades are rejected.
        let sim2 = gpa_simulate(
            Some(&tr),
            Some(&page),
            &[GpaSelection {
                key: "nope".into(),
                grade_value: 4.0,
            }],
        )
        .unwrap();
        assert_eq!(sim2.term_units, 0.0);
        assert!(sim2.term_gpa.is_none());
        assert!(gpa_simulate(
            Some(&tr),
            Some(&page),
            &[GpaSelection {
                key: "c9".into(),
                grade_value: -1.0
            }]
        )
        .is_err());
    }

    #[test]
    fn summary_only_transcript_uses_gpa_times_completed_units_baseline() {
        use crate::models::TranscriptSummary;
        let tr = Transcript {
            summary: TranscriptSummary {
                final_gpa: Some(3.6),
                completed_units: Some(30.0),
                ..Default::default()
            },
            terms: Vec::new(),
            ..Default::default()
        };
        let page = courses_page(vec![Course {
            key: "c9".into(),
            code: "c9".into(),
            name: "مقرر حالي".into(),
            units: Some(3),
            ..Default::default()
        }]);
        let ov = gpa_overview(Some(&tr), Some(&page));
        assert_eq!(ov.cumulative_gpa, Some(3.6));
        assert_eq!(ov.cumulative_units, 30.0);
        assert_eq!(ov.cumulative_points, 108.0); // 3.6 * 30
        assert!(ov.cumulative_available);
        assert!(ov.cumulative_note.is_none());

        let sim = gpa_simulate(
            Some(&tr),
            Some(&page),
            &[GpaSelection {
                key: "c9".into(),
                grade_value: 4.0,
            }],
        )
        .unwrap();
        assert_eq!(sim.term_gpa, Some(4.0));
        // (108 + 12) / (30 + 3) = 3.6363 -> 3.64 (baseline points preserved).
        assert_eq!(sim.projected_units, 33.0);
        assert_eq!(sim.projected_points, 120.0);
        assert_eq!(sim.cumulative_gpa, Some(3.64));
        assert!(sim.cumulative_available);
        assert!(sim.cumulative_note.is_none());

        // A summary-only transcript that also has terms still uses detailed
        // per-course rows when available.
        let detailed = sample_transcript();
        let ov_detailed = gpa_overview(Some(&detailed), Some(&page));
        assert!(ov_detailed.cumulative_available);
        assert_eq!(ov_detailed.cumulative_units, 8.0);
    }

    #[test]
    fn summary_only_without_required_baseline_disables_cumulative_simulation() {
        use crate::models::TranscriptSummary;
        let page = courses_page(vec![Course {
            key: "c9".into(),
            code: "c9".into(),
            name: "مقرر حالي".into(),
            units: Some(3),
            ..Default::default()
        }]);

        // Completed units missing: GPA alone cannot reconstruct baseline points.
        let missing_units = Transcript {
            summary: TranscriptSummary {
                final_gpa: Some(3.6),
                completed_units: None,
                ..Default::default()
            },
            ..Default::default()
        };
        let ov = gpa_overview(Some(&missing_units), Some(&page));
        assert!(!ov.cumulative_available);
        assert!(ov.cumulative_note.is_some());
        let sim = gpa_simulate(
            Some(&missing_units),
            Some(&page),
            &[GpaSelection {
                key: "c9".into(),
                grade_value: 4.0,
            }],
        )
        .unwrap();
        assert_eq!(sim.term_gpa, Some(4.0));
        assert!(sim.cumulative_gpa.is_none());
        assert_eq!(sim.projected_units, 0.0);
        assert_eq!(sim.projected_points, 0.0);
        assert!(!sim.cumulative_available);
        assert!(sim
            .cumulative_note
            .as_deref()
            .unwrap_or("")
            .contains("الوحدات"));

        // Final GPA missing: cannot project cumulative even with units.
        let missing_gpa = Transcript {
            summary: TranscriptSummary {
                final_gpa: None,
                completed_units: Some(30.0),
                ..Default::default()
            },
            ..Default::default()
        };
        let ov = gpa_overview(Some(&missing_gpa), Some(&page));
        assert!(!ov.cumulative_available);
        let sim = gpa_simulate(
            Some(&missing_gpa),
            Some(&page),
            &[GpaSelection {
                key: "c9".into(),
                grade_value: 3.0,
            }],
        )
        .unwrap();
        assert!(sim.cumulative_gpa.is_none());
        assert!(!sim.cumulative_available);
        assert!(sim
            .cumulative_note
            .as_deref()
            .unwrap_or("")
            .contains("المعدل التراكمي"));

        // Zero completed units with a non-zero final GPA is inconsistent and
        // must not silently drop the baseline.
        let inconsistent = Transcript {
            summary: TranscriptSummary {
                final_gpa: Some(3.6),
                completed_units: Some(0.0),
                ..Default::default()
            },
            ..Default::default()
        };
        let ov = gpa_overview(Some(&inconsistent), Some(&page));
        assert!(!ov.cumulative_available);
        assert!(ov.cumulative_note.is_some());
    }

    #[test]
    fn empty_transcript_overview_is_safe() {
        let ov = gpa_overview(None, None);
        assert!(ov.trend.is_empty());
        assert!(ov.current_courses.is_empty());
        assert!(!ov.grade_scale.is_empty());
        assert!(!ov.cumulative_available);
        assert!(ov.cumulative_note.is_some());
        let sim = gpa_simulate(None, None, &[]).unwrap();
        assert!(sim.term_gpa.is_none());
        assert!(sim.cumulative_gpa.is_none());
        assert!(!sim.cumulative_available);
        assert!(sim.cumulative_note.is_some());
    }
}
