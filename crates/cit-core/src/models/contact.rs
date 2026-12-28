use serde::{Deserialize, Serialize};

/// One message in the student <-> registration office conversation.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct ContactMessage {
    /// "student" | "admin" | "other"
    pub from: String,
    pub author: Option<String>,
    pub body: String,
    pub meta: Vec<String>,
}

/// Parsed `contact.php`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct ContactPage {
    pub message_count: Option<u32>,
    pub student_name: Option<String>,
    pub student_id: Option<String>,
    pub department: Option<String>,
    pub messages: Vec<ContactMessage>,
}
