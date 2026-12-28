use serde::{Deserialize, Serialize};

/// One class inside a timetable cell.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct TimetableEntry {
    pub course: String,
    /// First part of the first detail line: "نظري" / "عملي" (when present).
    pub kind: Option<String>,
    /// Second part of the first detail line: group ("مج 3") or room ("قاعة 156").
    pub group_room: Option<String>,
    /// All raw detail lines, in order.
    pub details: Vec<String>,
}

/// A cell of the weekly grid. `start_slot` is the 0-based index of the first
/// time slot in [`Timetable::slots`]; `span` is the colspan.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct TimetableCell {
    pub start_slot: usize,
    pub span: usize,
    pub entries: Vec<TimetableEntry>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct TimetableDay {
    /// e.g. "السبت"
    pub day: String,
    pub cells: Vec<TimetableCell>,
}

/// Parsed `timetable.php`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Timetable {
    pub term: String,
    pub student_name: String,
    pub student_id: String,
    /// Time slot headers, e.g. ["08:30 - 09:30", ...].
    pub slots: Vec<String>,
    pub days: Vec<TimetableDay>,
}
