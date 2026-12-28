use scraper::Html;

use super::util::*;
use crate::error::CoreError;
use crate::models::{ContactMessage, ContactPage};

const PAGE: &str = "التواصل";

/// Parse `contact.php` (messaging with the registration office).
pub fn parse_contact(html: &str) -> Result<ContactPage, CoreError> {
    let doc = Html::parse_document(html);
    let root = doc
        .select(&sel(".communication-box"))
        .next()
        .ok_or_else(|| CoreError::parse(PAGE, "لم يتم العثور على صفحة التواصل"))?;

    let mut page = ContactPage::default();

    if let Some(count) = root.select(&sel(".message-count")).next() {
        page.message_count = first_number(&text(&count)).map(|n| n.round() as u32);
    }

    for item in root.select(&sel(".communication-student-info .student-info-item")) {
        let t = text(&item);
        let value = after_colon(&t);
        let value = if value.is_empty() { None } else { Some(value) };
        if t.starts_with("الطالب") {
            page.student_name = value;
        } else if t.starts_with("رقم القيد") {
            page.student_id = value;
        } else if t.starts_with("القسم") {
            page.department = value;
        }
    }

    for row in root.select(&sel(".messages-container .message-row")) {
        let from = if has_class(&row, "student") {
            "student"
        } else if has_class(&row, "admin") {
            "admin"
        } else {
            "other"
        };
        let author = row
            .select(&sel(".message-author"))
            .next()
            .map(|e| text(&e))
            .filter(|s| !s.is_empty());
        let card = row.select(&sel(".message-card")).next();
        let mut body = card.map(|e| text(&e)).unwrap_or_else(|| text(&row));
        if let Some(a) = &author {
            if let Some(rest) = body.strip_prefix(a.as_str()) {
                let rest = rest.trim_start_matches([':', '：']).trim();
                if !rest.is_empty() {
                    body = rest.to_string();
                }
            }
        }
        if body.is_empty() {
            continue;
        }
        let meta: Vec<String> = row
            .select(&sel(".message-time, .message-date, .message-meta"))
            .map(|e| text(&e))
            .filter(|s| !s.is_empty())
            .collect();
        page.messages.push(ContactMessage {
            from: from.to_string(),
            author,
            body,
            meta,
        });
    }

    Ok(page)
}
