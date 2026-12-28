use scraper::Html;

use super::util::*;
use crate::error::CoreError;
use crate::models::{Timetable, TimetableCell, TimetableDay, TimetableEntry};

const PAGE: &str = "جدول المحاضرات";

/// Parse `timetable.php`.
pub fn parse_timetable(html: &str) -> Result<Timetable, CoreError> {
    let doc = Html::parse_document(html);
    let wrap = doc
        .select(&sel(".st-wrap"))
        .next()
        .ok_or_else(|| CoreError::parse(PAGE, "لم يتم العثور على الجدول"))?;

    let mut tt = Timetable::default();

    for span in wrap.select(&sel(".st-meta span")) {
        let t = text(&span);
        if let Some(v) = strip_label(&t, "اسم الطالب") {
            tt.student_name = v.to_string();
        } else if let Some(v) = strip_label(&t, "رقم القيد") {
            tt.student_id = v.to_string();
        } else if let Some(v) = strip_label(&t, "الفصل الدراسي") {
            tt.term = v.to_string();
        }
    }

    tt.slots = wrap
        .select(&sel("table thead th"))
        .skip(1)
        .map(|e| text(&e))
        .filter(|s| !s.is_empty())
        .collect();

    for tr in wrap.select(&sel("table tbody tr")) {
        let Some(day_el) = tr.select(&sel("th.st-day")).next() else {
            continue;
        };
        let day = text(&day_el);
        if day.is_empty() {
            continue;
        }

        let mut cells = Vec::new();
        let mut slot = 0usize;
        for td in tr.select(&sel("td")) {
            let span = td
                .value()
                .attr("colspan")
                .and_then(|v| v.trim().parse::<usize>().ok())
                .filter(|n| *n > 0)
                .unwrap_or(1);

            let mut entries = Vec::new();
            for entry_el in td.select(&sel(".st-entry")) {
                let course = entry_el
                    .select(&sel(".st-course"))
                    .next()
                    .map(|e| text(&e))
                    .unwrap_or_default();
                let details: Vec<String> = entry_el
                    .select(&sel(".st-detail"))
                    .map(|e| text(&e))
                    .filter(|s| !s.is_empty())
                    .collect();
                let (kind, group_room) = parse_first_detail(details.first().map(String::as_str));
                entries.push(TimetableEntry {
                    course,
                    kind,
                    group_room,
                    details,
                });
            }

            cells.push(TimetableCell {
                start_slot: slot,
                span,
                entries,
            });
            slot += span;
        }

        tt.days.push(TimetableDay { day, cells });
    }

    if tt.days.is_empty() && tt.slots.is_empty() {
        return Err(CoreError::parse(PAGE, "الجدول فارغ أو غير متوفر"));
    }

    Ok(tt)
}

/// "نظري - مج 3" -> (Some("نظري"), Some("مج 3"))
fn parse_first_detail(first: Option<&str>) -> (Option<String>, Option<String>) {
    let Some(first) = first else {
        return (None, None);
    };
    match first.split_once(" - ").or_else(|| first.split_once('-')) {
        Some((k, g)) => {
            let k = norm_text(k);
            let g = norm_text(g);
            (
                if k.is_empty() { None } else { Some(k) },
                if g.is_empty() { None } else { Some(g) },
            )
        }
        None => (Some(first.to_string()), None),
    }
}
