use serde::{Deserialize, Serialize};

use super::common::StrPair;

/// Cumulative summary at the top of the transcript.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct TranscriptSummary {
    /// All "label/value" pairs as shown in the summary table.
    pub pairs: Vec<StrPair>,
    pub registered_courses: Option<f64>,
    pub completed_courses: Option<f64>,
    pub registered_units: Option<f64>,
    pub completed_units: Option<f64>,
    pub final_gpa: Option<f64>,
    pub final_gpa_text: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct TranscriptCourse {
    pub index: u32,
    pub code: String,
    pub name: String,
    pub units_text: String,
    pub units: Option<f64>,
    /// Grade exactly as shown (could be numeric or a letter grade).
    pub grade: String,
    pub grade_value: Option<f64>,
    pub points_text: String,
    pub points: Option<f64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct TranscriptTerm {
    pub name: String,
    pub courses: Vec<TranscriptCourse>,
    /// Optional portal note under the term (e.g. zero-grade term note).
    pub note: Option<String>,
}

/// Parsed `transcript.php`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Transcript {
    pub student_name: String,
    pub student_id: String,
    pub major: String,
    pub summary: TranscriptSummary,
    pub terms: Vec<TranscriptTerm>,
}
