use serde::{Deserialize, Serialize};

/// One scheduled final exam.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Exam {
    pub index: Option<u32>,
    /// e.g. "اليوم 1"
    pub day_label: String,
    /// e.g. "السبت"
    pub weekday: Option<String>,
    /// Date exactly as shown on the portal, e.g. "02/01/2027" (dd/mm/yyyy).
    pub date: Option<String>,
    pub course_code: String,
    pub course_name: String,
}

/// Parsed `exams.php`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct ExamSchedule {
    pub term: String,
    pub student_name: String,
    pub student_id: String,
    pub scheduled_count: Option<u32>,
    pub exams: Vec<Exam>,
    pub warnings: Vec<String>,
    /// True when the portal shows the "لم تُنشر المواعيد بعد" state.
    pub unpublished: bool,
    /// Optional message for empty/unpublished states.
    pub message: Option<String>,
}
