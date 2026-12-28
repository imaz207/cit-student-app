use scraper::Html;

use super::util::*;
use crate::error::CoreError;
use crate::models::{Dashboard, DashboardMetrics, Metric, StrPair, StudentProfile, TextPanel};

const PAGE: &str = "الرئيسية";

/// Parse `dashboard.php`.
pub fn parse_dashboard(html: &str) -> Result<Dashboard, CoreError> {
    let doc = Html::parse_document(html);
    let root = doc
        .select(&sel(".sd"))
        .next()
        .ok_or_else(|| CoreError::parse(PAGE, "لم يتم العثور على محتوى الصفحة"))?;

    let hero = root
        .select(&sel(".hero"))
        .next()
        .ok_or_else(|| CoreError::parse(PAGE, "لم يتم العثور على بطاقة الطالب"))?;

    let full_name = hero
        .select(&sel("h2"))
        .next()
        .map(|e| text(&e))
        .unwrap_or_default();
    let photo_path = hero
        .select(&sel("img"))
        .next()
        .and_then(|e| attr(&e, "src"))
        .filter(|s| !s.is_empty());
    let hero_p = hero
        .select(&sel("p"))
        .next()
        .map(|e| text(&e))
        .unwrap_or_default();
    let term = hero
        .select(&sel("strong"))
        .next()
        .map(|e| text(&e))
        .unwrap_or_default();

    let (student_id, department) = parse_hero_paragraph(&hero_p);

    if full_name.is_empty() && student_id.is_empty() {
        return Err(CoreError::parse(PAGE, "تعذر تحديد بيانات الطالب"));
    }

    // Metrics (label + value pairs).
    let mut metrics = Vec::new();
    for m in root.select(&sel(".metrics .metric")) {
        let label = own_text(&m);
        let value = m
            .select(&sel("strong"))
            .next()
            .map(|e| text(&e))
            .unwrap_or_default();
        metrics.push(Metric { label, value });
    }
    let metrics_typed = fill_metrics(&metrics);

    // Display panels (plan progress, GPA trend, ...).
    let mut panels = Vec::new();
    for panel in root.select(&sel("section.panel")) {
        if panel.value().id() == Some("sd-profile") {
            continue;
        }
        let title = panel
            .select(&sel("h3"))
            .next()
            .map(|e| text(&e))
            .unwrap_or_default();
        let full = text(&panel);
        let body = full
            .strip_prefix(&title)
            .unwrap_or(&full)
            .trim()
            .to_string();
        panels.push(TextPanel { title, text: body });
    }

    // Personal data panel.
    let mut personal = Vec::new();
    for item in doc.select(&sel("#sd-profile .info > div")) {
        let label = item
            .select(&sel("small"))
            .next()
            .or_else(|| item.select(&sel("label")).next())
            .map(|e| text(&e))
            .unwrap_or_default();
        let value = if let Some(input) = item.select(&sel("input")).next() {
            attr(&input, "value").unwrap_or_default()
        } else {
            item.select(&sel("strong"))
                .next()
                .map(|e| text(&e))
                .unwrap_or_default()
        };
        personal.push(StrPair { label, value });
    }
    let csrf = doc
        .select(&sel("#sd-profile input[name=\"csrf\"]"))
        .next()
        .and_then(|e| attr(&e, "value"));

    let find_personal = |needle: &str| -> Option<String> {
        personal
            .iter()
            .find(|p| p.label.contains(needle))
            .map(|p| p.value.clone())
            .filter(|v| !v.is_empty())
    };

    let profile = StudentProfile {
        full_name,
        student_id,
        department,
        term,
        photo_path,
        sequence_number: find_personal("رقم التسلسل"),
        birth_date: find_personal("تاريخ الميلاد"),
        phone: find_personal("رقم الهاتف"),
        email: find_personal("البريد"),
    };

    Ok(Dashboard {
        profile,
        metrics,
        metrics_typed,
        panels,
        personal,
        csrf,
    })
}

/// "رقم القيد: 999999999 | القسم العام" -> ("999999999", "القسم العام")
fn parse_hero_paragraph(p: &str) -> (String, String) {
    let mut parts = p.split('|');
    let first = parts.next().unwrap_or("").trim();
    let student_id = if first.contains("رقم القيد") {
        after_colon(first)
    } else {
        first.to_string()
    };
    let department = parts.next().map(norm_text).unwrap_or_default();
    (student_id, department)
}

fn fill_metrics(metrics: &[Metric]) -> DashboardMetrics {
    let mut m = DashboardMetrics::default();
    for Metric { label, value } in metrics {
        if label.contains("المعدل التراكمي") {
            m.gpa = parse_f64(value);
        } else if label.contains("آخر معدل فصلي") {
            m.last_term_gpa = parse_f64(value);
        } else if label.contains("الوحدات المنجزة") {
            m.completed_units = parse_u32(value);
        } else if label.contains("المقررات المنجزة") {
            m.completed_courses = parse_u32(value);
        } else if label.contains("مقررات الفصل الحالي") {
            m.current_courses = parse_u32(value);
        } else if label.contains("وحدات الفصل الحالي") {
            m.current_units = parse_u32(value);
        } else if label.contains("المحاضرات المسجلة") {
            m.recorded_lectures = parse_u32(value);
        } else if label.contains("ساعات الغياب") {
            m.absence_hours = parse_u32(value);
        } else if label.contains("نسبة الغياب") {
            m.absence_percent = parse_f64(value);
        }
    }
    m
}
