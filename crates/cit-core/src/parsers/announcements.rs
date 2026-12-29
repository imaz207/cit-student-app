//! Parsers for the public announcements board on `https://cit.edu.ly/`.
//!
//! The homepage lists the latest announcements inside
//! `#announcements-scroll .announcement-card`; each card links to
//! `sitepages/announcement.php?id=N` which carries the date, full body and
//! (ignored by the app) an optional image.

use chrono::NaiveDate;
use scraper::Html;
use url::Url;

use super::util::*;
use crate::error::CoreError;
use crate::models::{AnnouncementCard, AnnouncementDetail};

const PAGE: &str = "إعلانات الكلية";
const SITE_ORIGIN: &str = "https://cit.edu.ly";
const ANNOUNCEMENT_PATH: &str = "/sitepages/announcement.php";
const MAX_ID: i64 = 1_000_000_000;

/// Parse an announcement id from a card link. Only same-site links to
/// `sitepages/announcement.php?id=<digits>` are accepted; anything else is
/// ignored so a strange href can never become a request to another host.
pub fn announcement_id_from_href(href: &str) -> Option<i64> {
    let raw = href.trim();
    if raw.is_empty() {
        return None;
    }
    let base = Url::parse(SITE_ORIGIN).ok()?;
    let url = base.join(raw).ok()?;
    if url.scheme() != "https" || url.host_str() != Some("cit.edu.ly") {
        return None;
    }
    if url.path() != ANNOUNCEMENT_PATH {
        return None;
    }
    let mut id: Option<i64> = None;
    for (k, v) in url.query_pairs() {
        if k == "id" {
            if id.is_some() {
                return None;
            }
            let parsed: i64 = v.parse().ok()?;
            if !(1..=MAX_ID).contains(&parsed) {
                return None;
            }
            id = Some(parsed);
        }
    }
    id
}

/// Canonical public URL of an announcement.
pub fn announcement_url(id: i64) -> String {
    format!("{SITE_ORIGIN}{ANNOUNCEMENT_PATH}?id={id}")
}

/// Parse the announcements section of the college homepage.
///
/// Returns cards in website order (newest first), de-duplicated by id. Cards
/// with a missing title or an invalid link are skipped.
pub fn parse_announcements_index(html: &str) -> Vec<AnnouncementCard> {
    let doc = Html::parse_document(html);
    let mut out: Vec<AnnouncementCard> = Vec::new();
    for card in doc.select(&sel("#announcements-scroll .announcement-card")) {
        let Some(href) = card
            .select(&sel("a.read-more-btn"))
            .next()
            .and_then(|a| attr(&a, "href"))
        else {
            continue;
        };
        let Some(id) = announcement_id_from_href(&href) else {
            continue;
        };
        if out.iter().any(|c| c.id == id) {
            continue;
        }
        let title = card
            .select(&sel("h3"))
            .next()
            .map(|e| text(&e))
            .unwrap_or_default();
        if title.is_empty() {
            continue;
        }
        let category = card
            .select(&sel(".announcement-tag span"))
            .next()
            .map(|e| text(&e))
            .unwrap_or_default();
        let excerpt = card
            .select(&sel("p"))
            .next()
            .map(|e| text(&e))
            .unwrap_or_default();
        out.push(AnnouncementCard {
            id,
            category,
            title,
            excerpt,
            url: announcement_url(id),
        });
    }
    out
}

/// Parse a single announcement detail page.
pub fn parse_announcement_detail(html: &str) -> Result<AnnouncementDetail, CoreError> {
    let doc = Html::parse_document(html);
    let root = doc
        .select(&sel(".announcement-details-card"))
        .next()
        .ok_or_else(|| CoreError::parse(PAGE, "لم يتم العثور على صفحة الإعلان"))?;

    let title = root
        .select(&sel(".announcement-details-heading"))
        .next()
        .map(|e| text(&e))
        .filter(|s| !s.is_empty());
    let category = root
        .select(&sel(".announcement-category"))
        .next()
        .map(|e| text(&e))
        .filter(|s| !s.is_empty());
    let date_text = root
        .select(&sel(".announcement-date"))
        .next()
        .map(|e| text(&e))
        .unwrap_or_default();
    let published_at = NaiveDate::parse_from_str(&date_text, "%d/%m/%Y")
        .ok()
        .or_else(|| parse_dmy(&date_text))
        .map(|d| d.format("%Y-%m-%d").to_string());
    let body = root
        .select(&sel(".announcement-details-content-inner"))
        .next()
        .map(|e| text(&e))
        .unwrap_or_default();

    if body.is_empty() && title.is_none() {
        return Err(CoreError::parse(PAGE, "صفحة الإعلان لا تحتوي على محتوى"));
    }

    Ok(AnnouncementDetail {
        title,
        category,
        date_text,
        published_at,
        body,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const INDEX_HTML: &str = r#"
    <section class="announcements-section">
      <div class="horizontal-scroll" id="announcements-scroll">
        <div class="announcement-card">
          <div class="announcement-tag"><i class="fa"></i><span> إعلانات عامة </span></div>
          <h3> مراجعة الجدول المبدئي للامتحانات </h3>
          <p> على جميع الطلبة مراجعة الجدول ... </p>
          <a href="sitepages/announcement.php?id=72" class="read-more-btn"><span>التفاصيل الكاملة</span></a>
        </div>
        <div class="announcement-card">
          <div class="announcement-tag"><i class="fa"></i><span> تنبيهات </span></div>
          <h3> ورشة عمل بعنوان: &quot;احمِ بياناتك&quot; </h3>
          <p> نص المقتطف </p>
          <a href="https://cit.edu.ly/sitepages/announcement.php?id=71" class="read-more-btn">التفاصيل</a>
        </div>
        <div class="announcement-card">
          <h3>رابط غريب</h3>
          <p>مرفوض</p>
          <a href="https://evil.example/sitepages/announcement.php?id=5" class="read-more-btn">التفاصيل</a>
        </div>
        <div class="announcement-card">
          <h3>بدون رابط</h3>
          <p>مرفوض</p>
        </div>
        <div class="announcement-card">
          <div class="announcement-tag"><span>إعلانات عامة</span></div>
          <h3></h3>
          <p>مرفوض</p>
          <a href="sitepages/announcement.php?id=70" class="read-more-btn">التفاصيل</a>
        </div>
      </div>
    </section>"#;

    const DETAIL_HTML: &str = r#"
    <article class="announcement-details-card">
      <div class="announcement-details-info">
        <span class="announcement-category"><i class="fa-solid fa-bullhorn"></i> إعلانات عامة </span>
        <h2 class="announcement-details-heading"> إعلان عن وظائف شاغرة </h2>
        <div class="announcement-date"><i class="fa-regular fa-calendar-alt"></i> 11/11/2025 </div>
      </div>
      <div class="announcement-details-content">
        <div class="announcement-details-content-inner">
          إعلان عن وظائف شاغرة
          تُعلن كلية التقنية الصناعية – مصراتة عن استمرار استقبال طلبات التوظيف.
        </div>
      </div>
    </article>"#;

    #[test]
    fn parses_index_cards_and_rejects_unsafe_links() {
        let cards = parse_announcements_index(INDEX_HTML);
        assert_eq!(cards.len(), 2);
        assert_eq!(cards[0].id, 72);
        assert_eq!(cards[0].category, "إعلانات عامة");
        assert_eq!(cards[0].title, "مراجعة الجدول المبدئي للامتحانات");
        assert_eq!(
            cards[0].url,
            "https://cit.edu.ly/sitepages/announcement.php?id=72"
        );
        assert_eq!(cards[1].id, 71);
        assert_eq!(cards[1].title, "ورشة عمل بعنوان: \"احمِ بياناتك\"");
        assert_eq!(
            cards[1].url,
            "https://cit.edu.ly/sitepages/announcement.php?id=71"
        );
    }

    #[test]
    fn announcement_links_are_strict() {
        assert_eq!(
            announcement_id_from_href("sitepages/announcement.php?id=72"),
            Some(72)
        );
        assert_eq!(
            announcement_id_from_href("/sitepages/announcement.php?id=5"),
            Some(5)
        );
        assert_eq!(
            announcement_id_from_href("https://cit.edu.ly/sitepages/announcement.php?id=9"),
            Some(9)
        );
        assert_eq!(
            announcement_id_from_href("http://cit.edu.ly/sitepages/announcement.php?id=9"),
            None
        );
        assert_eq!(
            announcement_id_from_href("https://erp.cit.edu.ly/sitepages/announcement.php?id=9"),
            None
        );
        assert_eq!(
            announcement_id_from_href("sitepages/announcement.php?id=abc"),
            None
        );
        assert_eq!(
            announcement_id_from_href("sitepages/announcement.php?id=0"),
            None
        );
        assert_eq!(
            announcement_id_from_href("sitepages/announcement.php?id=1&id=2"),
            None
        );
        assert_eq!(announcement_id_from_href("javascript:alert(1)"), None);
        assert_eq!(announcement_id_from_href(""), None);
    }

    #[test]
    fn parses_detail_page() {
        let d = parse_announcement_detail(DETAIL_HTML).expect("detail");
        assert_eq!(d.title.as_deref(), Some("إعلان عن وظائف شاغرة"));
        assert_eq!(d.category.as_deref(), Some("إعلانات عامة"));
        assert_eq!(d.date_text, "11/11/2025");
        assert_eq!(d.published_at.as_deref(), Some("2025-11-11"));
        assert!(d.body.contains("استمرار استقبال طلبات التوظيف"));
    }

    #[test]
    fn missing_root_is_a_parse_error() {
        assert!(parse_announcement_detail("<html><body>nothing</body></html>").is_err());
    }

    #[test]
    fn empty_index_is_empty_vec() {
        assert!(parse_announcements_index("<html><body></body></html>").is_empty());
    }
}
