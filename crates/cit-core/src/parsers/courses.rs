use scraper::Html;

use super::util::*;
use crate::error::CoreError;
use crate::models::{
    AttendanceStat, AttendanceStatus, Course, CoursesPage, CourseworkItem, CourseworkTotal,
    Lecture, Metric,
};

const PAGE: &str = "مقررات الفصل";

/// Parse `courses.php`.
pub fn parse_courses(html: &str) -> Result<CoursesPage, CoreError> {
    let doc = Html::parse_document(html);
    let sc = doc
        .select(&sel(".sc"))
        .next()
        .ok_or_else(|| CoreError::parse(PAGE, "لم يتم العثور على محتوى الصفحة"))?;

    let mut page = CoursesPage {
        term: direct_child(&sc, "p").map(|e| text(&e)).unwrap_or_default(),
        ..Default::default()
    };

    for m in sc.select(&sel(".summary .metric")) {
        let label = own_text(&m);
        let value = m
            .select(&sel("b"))
            .next()
            .map(|e| text(&e))
            .unwrap_or_default();
        page.summary.push(Metric { label, value });
    }

    struct Choice {
        name: String,
        code: String,
        units: Option<u32>,
        units_text: String,
    }

    let mut choices: Vec<(String, Choice)> = Vec::new();
    for b in sc.select(&sel(".choice[data-key]")) {
        let key = attr(&b, "data-key").unwrap_or_default();
        let name = b
            .select(&sel("b"))
            .next()
            .map(|e| text(&e))
            .unwrap_or_default();
        let small = b
            .select(&sel("small"))
            .next()
            .map(|e| text(&e))
            .unwrap_or_default();
        let (code, units_text) = split_dot(&small);
        choices.push((
            key,
            Choice {
                name,
                code,
                units: first_number(&units_text).map(|n| n.round() as u32),
                units_text,
            },
        ));
    }

    for (idx, art) in sc.select(&sel("article.sc-course")).enumerate() {
        let key = art
            .value()
            .id()
            .and_then(|id| id.strip_prefix("sc-course-"))
            .map(str::to_string)
            .filter(|s| !s.is_empty())
            .or_else(|| choices.get(idx).map(|(k, _)| k.clone()))
            .unwrap_or_else(|| format!("course-{}", idx + 1));
        let choice = choices.iter().find(|(k, _)| *k == key).map(|(_, c)| c);

        let h2 = art
            .select(&sel("h2"))
            .next()
            .map(|e| text(&e))
            .unwrap_or_default();
        let p = art
            .select(&sel("p"))
            .next()
            .map(|e| text(&e))
            .unwrap_or_default();
        let (p_code, p_units_text) = split_dot(&p);

        let name = if h2.is_empty() {
            choice.map(|c| c.name.clone()).unwrap_or_default()
        } else {
            h2
        };
        let code = if p_code.is_empty() {
            choice.map(|c| c.code.clone()).unwrap_or_default()
        } else {
            p_code
        };
        let units_text = if p_units_text.is_empty() {
            choice.map(|c| c.units_text.clone()).unwrap_or_default()
        } else {
            p_units_text
        };
        let units = first_number(&units_text)
            .map(|n| n.round() as u32)
            .or_else(|| choice.and_then(|c| c.units));

        // "مجموعة النظري: 2 | مجموعة العملي: —"
        let group_text = art
            .select(&sel("small"))
            .map(|e| text(&e))
            .find(|s| s.contains("مجموعة"))
            .unwrap_or_default();
        let mut theory_group = None;
        let mut practical_group = None;
        for part in group_text.split('|') {
            let part = norm_text(part);
            if let Some(v) = strip_label(&part, "مجموعة النظري") {
                theory_group = clean_dash(v);
            } else if let Some(v) = strip_label(&part, "مجموعة العملي") {
                practical_group = clean_dash(v);
            }
        }

        let mut attendance_stats = Vec::new();
        let mut lectures = Vec::new();
        let mut coursework = Vec::new();
        let mut coursework_total = None;

        if let Some(sec) = art
            .select(&sel("section[data-section=\"lectures\"]"))
            .next()
        {
            for m in sec.select(&sel(".stats .metric")) {
                let label = own_text(&m);
                let percent_text = m
                    .select(&sel("b"))
                    .next()
                    .map(|e| text(&e))
                    .unwrap_or_default();
                let details: Vec<String> = m
                    .select(&sel("small"))
                    .map(|e| text(&e))
                    .filter(|s| !s.is_empty())
                    .collect();
                let get = |k: &str| value_in_details(&details, k).and_then(|v| parse_u32(&v));
                attendance_stats.push(AttendanceStat {
                    percent: parse_f64(&percent_text),
                    registered_hours: get("الساعات المسجلة"),
                    present: get("الحضور"),
                    absent: get("الغياب"),
                    unrecorded: get("غير مرصودة"),
                    label,
                    percent_text,
                    details,
                });
            }

            for tr in sec.select(&sel("table tbody tr")) {
                let cells: Vec<_> = tr.select(&sel("td")).collect();
                if cells.len() < 7 {
                    continue;
                }
                let index = parse_u32(&text(&cells[0])).unwrap_or(lectures.len() as u32 + 1);
                let title = text(&cells[1]);
                let date = text(&cells[2]);
                let kind = text(&cells[3]);
                let hours_text = text(&cells[4]);
                let notes = text(&cells[5]);
                let attendance_text = text(&cells[6]);
                let class = cells[6].value().attr("class").unwrap_or("");
                let attendance = if class.split_whitespace().any(|c| c == "good") {
                    AttendanceStatus::Present
                } else if class.split_whitespace().any(|c| c == "bad") {
                    AttendanceStatus::Absent
                } else if attendance_text == "حاضر" {
                    AttendanceStatus::Present
                } else if attendance_text == "غائب" {
                    AttendanceStatus::Absent
                } else {
                    AttendanceStatus::Other
                };

                lectures.push(Lecture {
                    index,
                    title,
                    date,
                    kind,
                    hours: parse_f64(&hours_text),
                    hours_text,
                    notes,
                    attendance_text,
                    attendance,
                });
            }
        }

        if let Some(sec) = art.select(&sel("section[data-section=\"grades\"]")).next() {
            for tr in sec.select(&sel("table tbody tr")) {
                let cells: Vec<_> = tr.select(&sel("th, td")).collect();
                if cells.is_empty() {
                    continue;
                }
                let first = text(&cells[0]);
                if cells[0].value().name() == "th" || first == "المجموع" {
                    if cells.len() >= 3 {
                        let max_text = text(&cells[cells.len() - 2]);
                        let earned_text = text(&cells[cells.len() - 1]);
                        coursework_total = Some(CourseworkTotal {
                            max_score: parse_f64(&max_text),
                            earned_score: parse_f64(&earned_text),
                            max_text,
                            earned_text,
                        });
                    }
                    continue;
                }
                if cells.len() < 5 {
                    continue;
                }
                let index = parse_u32(&text(&cells[0])).unwrap_or(coursework.len() as u32 + 1);
                let title = text(&cells[1]);
                let kind = text(&cells[2]);
                let max_text = text(&cells[3]);
                let earned_text = text(&cells[4]);
                coursework.push(CourseworkItem {
                    index,
                    title,
                    kind,
                    max_score: parse_f64(&max_text),
                    earned_score: parse_f64(&earned_text),
                    max_text,
                    earned_text,
                });
            }
        }

        page.courses.push(Course {
            key,
            code,
            name,
            units,
            units_text,
            theory_group,
            practical_group,
            attendance_stats,
            lectures,
            coursework,
            coursework_total,
        });
    }

    Ok(page)
}

/// "ع26101 · 2 وحدات" -> ("ع26101", "2 وحدات")
fn split_dot(s: &str) -> (String, String) {
    let s = norm_text(s);
    match s.split_once('·').or_else(|| s.split_once('•')) {
        Some((a, b)) => (norm_text(a), norm_text(b)),
        None => (s, String::new()),
    }
}

fn clean_dash(v: &str) -> Option<String> {
    let v = norm_text(v);
    if v.is_empty() || v == "—" || v == "-" || v == "–" || v == "--" {
        None
    } else {
        Some(v)
    }
}
