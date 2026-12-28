use serde::{Deserialize, Serialize};

use super::common::Metric;

/// Attendance marker of a single lecture.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AttendanceStatus {
    Present,
    Absent,
    #[default]
    Other,
}

/// Absence statistics for theory/practical of a course.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct AttendanceStat {
    /// e.g. "غياب النظري"
    pub label: String,
    /// e.g. "28.57%" or "—"
    pub percent_text: String,
    pub percent: Option<f64>,
    pub registered_hours: Option<u32>,
    pub present: Option<u32>,
    pub absent: Option<u32>,
    pub unrecorded: Option<u32>,
    /// Raw `<small>` lines, kept for robustness.
    pub details: Vec<String>,
}

/// A single lecture row with attendance.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Lecture {
    pub index: u32,
    pub title: String,
    pub date: String,
    pub kind: String,
    pub hours: Option<f64>,
    pub hours_text: String,
    pub notes: String,
    pub attendance_text: String,
    pub attendance: AttendanceStatus,
}

/// One "أعمال الفصل" row.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct CourseworkItem {
    pub index: u32,
    pub title: String,
    pub kind: String,
    pub max_score: Option<f64>,
    pub earned_score: Option<f64>,
    pub max_text: String,
    pub earned_text: String,
}

/// The "المجموع" row of the coursework table.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct CourseworkTotal {
    pub max_score: Option<f64>,
    pub earned_score: Option<f64>,
    pub max_text: String,
    pub earned_text: String,
}

/// A registered course with its attendance and coursework details.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Course {
    /// Portal key used in `#sc-course-<key>` and `data-key`.
    pub key: String,
    pub code: String,
    pub name: String,
    pub units: Option<u32>,
    pub units_text: String,
    pub theory_group: Option<String>,
    pub practical_group: Option<String>,
    pub attendance_stats: Vec<AttendanceStat>,
    pub lectures: Vec<Lecture>,
    pub coursework: Vec<CourseworkItem>,
    pub coursework_total: Option<CourseworkTotal>,
}

/// Parsed `courses.php`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct CoursesPage {
    pub term: String,
    pub summary: Vec<Metric>,
    pub courses: Vec<Course>,
}
