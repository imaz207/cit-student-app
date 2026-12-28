use serde::{Deserialize, Serialize};

use super::common::{Metric, StrPair};

/// Student identity as shown in the dashboard hero card.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct StudentProfile {
    pub full_name: String,
    pub student_id: String,
    pub department: String,
    pub term: String,
    pub photo_path: Option<String>,
    pub sequence_number: Option<String>,
    pub birth_date: Option<String>,
    pub phone: Option<String>,
    pub email: Option<String>,
}

/// Typed view of the known dashboard metrics. Values that are not numeric on
/// the page (e.g. "—") stay `None`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct DashboardMetrics {
    pub gpa: Option<f64>,
    pub last_term_gpa: Option<f64>,
    pub completed_units: Option<u32>,
    pub completed_courses: Option<u32>,
    pub current_courses: Option<u32>,
    pub current_units: Option<u32>,
    pub recorded_lectures: Option<u32>,
    pub absence_hours: Option<u32>,
    pub absence_percent: Option<f64>,
}

/// A dashboard panel rendered as title + plain text (plan progress, GPA trend).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TextPanel {
    pub title: String,
    pub text: String,
}

/// Parsed `dashboard.php`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Dashboard {
    pub profile: StudentProfile,
    /// All metrics in page order (label + raw value string).
    pub metrics: Vec<Metric>,
    pub metrics_typed: DashboardMetrics,
    pub panels: Vec<TextPanel>,
    /// Rows of the "البيانات الشخصية" panel.
    pub personal: Vec<StrPair>,
    /// CSRF token required when updating the email through the portal.
    pub csrf: Option<String>,
}
