use serde::{Deserialize, Serialize};

use super::common::{Link, Metric, StrPair};

/// One row of the required-courses plan table.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct PlanItem {
    pub index: u32,
    pub code: String,
    pub name: String,
    /// e.g. "منجز" / "غير منجز"
    pub completion: String,
    /// e.g. "متاح" / "غير متاح"
    pub availability: String,
    /// Portal state: "done" | "open" | "pending"
    pub state: Option<String>,
    /// Links found inside the availability cell (download links when available).
    pub links: Vec<Link>,
}

/// Parsed `coursesplan.php` (المقررات المطلوبة من الطالب).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct RequiredPlan {
    pub stats: Vec<Metric>,
    pub completion_percent: Option<f64>,
    pub completion_text: String,
    pub remaining_text: String,
    pub identity: Vec<StrPair>,
    pub items: Vec<PlanItem>,
    pub empty: bool,
    pub empty_message: Option<String>,
}
