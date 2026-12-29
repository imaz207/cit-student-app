use chrono::NaiveDate;
use scraper::{ElementRef, Selector};

/// Build a static selector. Panics only on a programming error (bad literal).
pub fn sel(css: &str) -> Selector {
    Selector::parse(css).unwrap_or_else(|e| panic!("invalid static selector {css:?}: {e:?}"))
}

/// Collapse whitespace and strip bidi/zero-width marks commonly found in
/// Arabic HTML output.
pub fn norm_text(raw: &str) -> String {
    raw.replace(
        [
            '\u{200f}', '\u{200e}', '\u{202a}', '\u{202b}', '\u{202c}', '\u{00a0}',
        ],
        " ",
    )
    .split_whitespace()
    .collect::<Vec<_>>()
    .join(" ")
}

/// Text of an element including all descendants, normalized.
pub fn text(el: &ElementRef<'_>) -> String {
    norm_text(&el.text().collect::<String>())
}

/// Only the direct text nodes of an element (excludes child elements such as
/// `<strong>` or `<span>`). Useful to read a label that is followed by a value
/// element.
pub fn own_text(el: &ElementRef<'_>) -> String {
    let mut out = String::new();
    for child in el.children() {
        if let Some(t) = child.value().as_text() {
            out.push_str(&t.text);
            out.push(' ');
        }
    }
    norm_text(&out)
}

pub fn attr(el: &ElementRef<'_>, name: &str) -> Option<String> {
    el.value().attr(name).map(norm_text)
}

pub fn has_class(el: &ElementRef<'_>, class: &str) -> bool {
    el.value()
        .attr("class")
        .is_some_and(|c| c.split_whitespace().any(|x| x == class))
}

/// Parse a `dd/mm/yyyy` date (the format used by the college website and the
/// exam schedule). Accepts single-digit day/month and rejects invalid dates.
pub fn parse_dmy(s: &str) -> Option<NaiveDate> {
    let t = norm_text(s);
    let mut parts = t.split('/');
    let d: u32 = parts.next()?.trim().parse().ok()?;
    let m: u32 = parts.next()?.trim().parse().ok()?;
    let y: i32 = parts.next()?.trim().parse().ok()?;
    if parts.next().is_some() || !(1900..=2200).contains(&y) {
        return None;
    }
    NaiveDate::from_ymd_opt(y, m, d)
}

/// Parse a standalone number; returns `None` for "—", "-", empty, etc.
pub fn parse_f64(s: &str) -> Option<f64> {
    let t = norm_text(s).replace([',', '%'], "");
    let t = t.trim();
    if t.is_empty() || t == "—" || t == "-" || t == "–" || t == "--" {
        return None;
    }
    t.parse::<f64>().ok()
}

pub fn parse_u32(s: &str) -> Option<u32> {
    parse_f64(s).and_then(|v| {
        if v.is_finite() && v >= 0.0 {
            Some(v.round() as u32)
        } else {
            None
        }
    })
}

/// Extract the first decimal number embedded in a longer string.
pub fn first_number(s: &str) -> Option<f64> {
    let t = norm_text(s).replace(',', "");
    let mut num = String::new();
    let mut seen_digit = false;
    for ch in t.chars() {
        if ch.is_ascii_digit() {
            num.push(ch);
            seen_digit = true;
        } else if (ch == '.' || ch == '٫') && seen_digit && !num.contains('.') {
            num.push('.');
        } else if seen_digit {
            break;
        }
    }
    if !seen_digit {
        return None;
    }
    let trimmed = num.trim_end_matches('.');
    trimmed.parse::<f64>().ok()
}

/// Value after the first `:` (e.g. "رقم القيد: 123" -> "123").
pub fn after_colon(s: &str) -> String {
    match s.split_once(':') {
        Some((_, v)) => norm_text(v),
        None => norm_text(s),
    }
}

/// Split "label: value" into its two normalized parts.
pub fn split_colon(s: &str) -> (String, String) {
    match s.split_once(':') {
        Some((k, v)) => (norm_text(k), norm_text(v)),
        None => (norm_text(s), String::new()),
    }
}

/// Strip an Arabic prefix label (e.g. "اسم الطالب:") from a normalized string.
pub fn strip_label<'a>(s: &'a str, label: &str) -> Option<&'a str> {
    let rest = s.strip_prefix(label)?;
    Some(rest.trim_start_matches(':').trim())
}

/// Find the first direct child element with the given tag name.
pub fn direct_child<'a>(el: &'a ElementRef<'a>, tag: &str) -> Option<ElementRef<'a>> {
    el.children()
        .filter_map(ElementRef::wrap)
        .find(|c| c.value().name() == tag)
}

/// Number following a label inside one of several lines. Lines may contain
/// multiple `label: value` pairs separated by `|`.
///
/// Example: lines = ["الحضور: 20 | الغياب: 8"], key = "الغياب" -> Some("8")
pub fn value_in_details(lines: &[String], key: &str) -> Option<String> {
    for line in lines {
        for part in line.split('|') {
            let part = norm_text(part);
            if let Some(rest) = strip_label(&part, key) {
                if !rest.is_empty() && rest != "—" && rest != "-" {
                    return Some(rest.to_string());
                }
            }
        }
    }
    None
}
