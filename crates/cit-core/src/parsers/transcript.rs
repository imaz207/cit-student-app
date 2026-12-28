use scraper::Html;

use super::util::*;
use crate::error::CoreError;
use crate::models::{StrPair, Transcript, TranscriptCourse, TranscriptSummary, TranscriptTerm};

const PAGE: &str = "كشف الدرجات";

/// Parse `transcript.php`.
pub fn parse_transcript(html: &str) -> Result<Transcript, CoreError> {
    let doc = Html::parse_document(html);
    let root = doc
        .select(&sel(".tr-page"))
        .next()
        .ok_or_else(|| CoreError::parse(PAGE, "لم يتم العثور على صفحة كشف الدرجات"))?;

    let mut transcript = Transcript::default();

    for span in root.select(&sel(".tr-info span")) {
        let t = text(&span);
        if let Some(v) = strip_label(&t, "اسم الطالب") {
            transcript.student_name = v.to_string();
        } else if let Some(v) = strip_label(&t, "رقم القيد") {
            transcript.student_id = v.to_string();
        } else if let Some(v) = strip_label(&t, "التخصص") {
            transcript.major = v.to_string();
        }
    }

    // Cumulative summary table.
    let mut summary = TranscriptSummary::default();
    if let Some(table) = root.select(&sel(".tr-summary")).next() {
        for tr in table.select(&sel("tr")) {
            let cells: Vec<_> = tr.select(&sel("th, td")).collect();
            if cells.is_empty() {
                continue;
            }
            // Row shapes:
            //  [th label, td value, th label, td value]
            //  [th label, td value (colspan)]
            let mut i = 0;
            while i < cells.len() {
                let is_th = cells[i].value().name() == "th";
                if is_th {
                    let label = text(&cells[i]);
                    let value = cells.get(i + 1).map(|c| text(c)).unwrap_or_default();
                    summary.pairs.push(StrPair {
                        label: label.clone(),
                        value: value.clone(),
                    });
                    if label.contains("مقررات مسجلة") {
                        summary.registered_courses = parse_f64(&value);
                    } else if label.contains("مقررات منجزة") {
                        summary.completed_courses = parse_f64(&value);
                    } else if label.contains("وحدات مسجلة") {
                        summary.registered_units = parse_f64(&value);
                    } else if label.contains("وحدات منجزة") {
                        summary.completed_units = parse_f64(&value);
                    } else if label.contains("المعدل التراكمي") {
                        summary.final_gpa_text = value.clone();
                        summary.final_gpa = parse_f64(&value);
                    }
                    i += 2;
                } else {
                    i += 1;
                }
            }
        }
    }
    transcript.summary = summary;

    // Terms.
    for sec in root.select(&sel("section.tr-sem")) {
        let name = sec
            .select(&sel("h3"))
            .next()
            .map(|e| text(&e))
            .unwrap_or_default();
        let note = sec
            .select(&sel("p.tr-note"))
            .next()
            .map(|e| text(&e))
            .filter(|s| !s.is_empty());
        let mut courses = Vec::new();
        for tr in sec.select(&sel("table tbody tr")) {
            let cells: Vec<_> = tr.select(&sel("td")).collect();
            if cells.len() < 6 {
                continue;
            }
            let index = parse_u32(&text(&cells[0])).unwrap_or(courses.len() as u32 + 1);
            let code = text(&cells[1]);
            let name = text(&cells[2]);
            let units_text = text(&cells[3]);
            let grade = text(&cells[4]);
            let points_text = text(&cells[5]);
            courses.push(TranscriptCourse {
                index,
                code,
                name,
                units: parse_f64(&units_text),
                units_text,
                grade_value: parse_f64(&grade),
                grade,
                points: parse_f64(&points_text),
                points_text,
            });
        }
        transcript.terms.push(TranscriptTerm {
            name,
            courses,
            note,
        });
    }

    Ok(transcript)
}
