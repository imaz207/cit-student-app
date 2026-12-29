//! Public announcements published on the college website (`cit.edu.ly`).
//!
//! Announcements are public data: they are not tied to any student account and
//! never include portal credentials or cookies.

use serde::{Deserialize, Serialize};

/// One announcement card as listed on the college homepage.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AnnouncementCard {
    pub id: i64,
    pub category: String,
    pub title: String,
    pub excerpt: String,
    pub url: String,
}

/// Full details parsed from `sitepages/announcement.php?id=N`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AnnouncementDetail {
    pub title: Option<String>,
    pub category: Option<String>,
    pub date_text: String,
    /// ISO date (`yyyy-mm-dd`) when the website date could be parsed.
    pub published_at: Option<String>,
    pub body: String,
}

/// Announcement as stored locally and sent to the UI.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Announcement {
    pub id: i64,
    pub category: String,
    pub title: String,
    pub excerpt: String,
    /// Full body, when its detail page has been fetched at least once.
    pub body: Option<String>,
    /// Raw website date (`dd/mm/yyyy`) for display.
    pub date_text: String,
    /// ISO date (`yyyy-mm-dd`) for sorting when available.
    pub published_at: Option<String>,
    pub url: String,
    pub fetched_at: i64,
}
