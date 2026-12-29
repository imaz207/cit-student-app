//! Pure HTML parsers, one module per portal page.
//!
//! Parsers never touch the network; they take an HTML string and return typed
//! models. Each page is isolated in its own module so a portal redesign only
//! requires updating one parser and its fixture-based tests.

pub mod announcements;
pub mod contact;
pub mod courses;
pub mod dashboard;
pub mod exams;
pub mod plan;
pub mod timetable;
pub mod transcript;
pub mod util;

pub use announcements::{
    announcement_id_from_href, announcement_url, parse_announcement_detail,
    parse_announcements_index,
};
pub use contact::parse_contact;
pub use courses::parse_courses;
pub use dashboard::parse_dashboard;
pub use exams::parse_exams;
pub use plan::parse_plan;
pub use timetable::parse_timetable;
pub use transcript::parse_transcript;

use scraper::Html;

use crate::models::GenericPage;

/// Best-effort plain-text extraction for pages that are not modelled yet.
pub fn parse_generic_page(html: &str) -> GenericPage {
    let doc = Html::parse_document(html);
    let title = doc
        .select(&util::sel("main h1"))
        .next()
        .or_else(|| doc.select(&util::sel("h1")).next())
        .or_else(|| doc.select(&util::sel("title")).next())
        .map(|e| util::text(&e))
        .unwrap_or_default();
    let main_text = doc
        .select(&util::sel("main"))
        .next()
        .or_else(|| doc.select(&util::sel("body")).next())
        .map(|e| util::text(&e))
        .unwrap_or_default();
    let trimmed: String = main_text.chars().take(1800).collect();
    GenericPage {
        title,
        excerpt: trimmed,
    }
}
