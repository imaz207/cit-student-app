use scraper::Html;

use super::util::*;
use crate::error::CoreError;
use crate::models::{Exam, ExamSchedule};

const PAGE: &str = "جدول الامتحانات النهائية";

/// Parse `exams.php`.
pub fn parse_exams(html: &str) -> Result<ExamSchedule, CoreError> {
    let doc = Html::parse_document(html);
    let root = doc
        .select(&sel(".cit-exam"))
        .next()
        .ok_or_else(|| CoreError::parse(PAGE, "لم يتم العثور على صفحة الامتحانات"))?;

    let mut s = ExamSchedule {
        term: root
            .select(&sel(".cit-exam-term"))
            .next()
            .map(|e| text(&e))
            .unwrap_or_default(),
        ..Default::default()
    };

    if let Some(p) = root.select(&sel(".cit-exam-head p")).next() {
        let ptext = text(&p);
        if let Some((name, rest)) = ptext.split_once('—') {
            s.student_name = norm_text(name);
            let rest = norm_text(rest);
            if let Some(v) = strip_label(&rest, "رقم القيد") {
                s.student_id = v.to_string();
            }
        } else if let Some((name, rest)) = ptext.split_once("رقم القيد:") {
            s.student_name = norm_text(name.trim_end_matches(['-', '–', '—']));
            s.student_id = norm_text(rest);
        }
    }

    s.scheduled_count = root
        .select(&sel(".cit-exam-stat b"))
        .next()
        .and_then(|e| parse_u32(&text(&e)))
        .or_else(|| {
            root.select(&sel(".cit-exam-stat")).next().and_then(|e| {
                let t = text(&e);
                strip_label(&t, "المواعيد المحددة").and_then(parse_u32)
            })
        });

    for warn in root.select(&sel(".exam-warning")) {
        let t = text(&warn);
        if !t.is_empty() {
            s.warnings.push(t);
        }
    }

    if let Some(unpublished) = root.select(&sel(".cit-exam-unpublished")).next() {
        s.unpublished = true;
        let strong = unpublished
            .select(&sel("strong"))
            .next()
            .map(|e| text(&e))
            .unwrap_or_default();
        let full = text(&unpublished);
        let body = full.strip_prefix(&strong).unwrap_or(&full).trim();
        let msg = if strong.is_empty() {
            full
        } else if body.is_empty() {
            strong
        } else {
            format!("{strong} — {body}")
        };
        if !msg.is_empty() {
            s.message = Some(msg);
        }
    } else if let Some(empty) = root.select(&sel(".exam-empty")).next() {
        let t = text(&empty);
        if !t.is_empty() {
            s.message = Some(t);
        }
    }

    for row in root.select(&sel("table tbody tr")) {
        let cells: Vec<_> = row.select(&sel("td")).collect();
        if cells.len() < 4 {
            continue;
        }
        let index = parse_u32(&text(&cells[0]));
        let day_cell = &cells[1];
        let day_label = own_text(day_cell);
        let mut weekday = None;
        let mut date = None;
        for sp in day_cell.select(&sel(".exam-date")) {
            let t = text(&sp);
            if t.contains('/') && t.chars().any(|c| c.is_ascii_digit()) {
                if date.is_none() {
                    date = Some(t);
                }
            } else if weekday.is_none() && !t.is_empty() {
                weekday = Some(t);
            }
        }
        let course_code = text(&cells[2]);
        let course_name = text(&cells[3]);
        if course_code.is_empty() && course_name.is_empty() {
            continue;
        }
        s.exams.push(Exam {
            index,
            day_label: if day_label.is_empty() {
                "—".to_string()
            } else {
                day_label
            },
            weekday,
            date,
            course_code,
            course_name,
        });
    }

    if s.exams.is_empty() && s.message.is_none() && !s.unpublished {
        s.message = Some("لا توجد مواعيد امتحانات معروضة حالياً.".to_string());
    }

    Ok(s)
}
