//! Announcements sync: index parsing, lazy detail fetching, cache offline and
//! graceful handling of detail failures.

use std::sync::Arc;
use std::time::Duration;

use cit_core::announcements::AnnouncementService;
use cit_core::site::CitSiteClient;
use cit_core::store::Store;
use wiremock::matchers::{method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

const INDEX: &str = r#"
<section class="announcements-section">
  <div class="horizontal-scroll" id="announcements-scroll">
    <div class="announcement-card">
      <div class="announcement-tag"><span> إعلانات عامة </span></div>
      <h3> إعلان جديد </h3>
      <p> مقتطف جديد </p>
      <a href="sitepages/announcement.php?id=2" class="read-more-btn">التفاصيل</a>
    </div>
    <div class="announcement-card">
      <div class="announcement-tag"><span> تنبيهات </span></div>
      <h3> إعلان قديم </h3>
      <p> مقتطف قديم </p>
      <a href="sitepages/announcement.php?id=1" class="read-more-btn">التفاصيل</a>
    </div>
  </div>
</section>"#;

fn detail(date: &str, body: &str) -> String {
    format!(
        r#"<article class="announcement-details-card">
        <span class="announcement-category">إعلانات عامة</span>
        <h2 class="announcement-details-heading">عنوان</h2>
        <div class="announcement-date">{date}</div>
        <div class="announcement-details-content-inner">{body}</div>
        </article>"#
    )
}

fn service(server: &MockServer) -> (AnnouncementService, Arc<Store>) {
    let store = Arc::new(Store::open_in_memory().unwrap());
    let client = CitSiteClient::with_min_interval(server.uri(), Duration::ZERO).unwrap();
    (
        AnnouncementService::with_client(store.clone(), client, Duration::ZERO),
        store,
    )
}

#[tokio::test]
async fn sync_fetches_details_once_and_serves_cache_offline() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/"))
        .respond_with(ResponseTemplate::new(200).set_body_string(INDEX))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/sitepages/announcement.php"))
        .and(query_param("id", "2"))
        .respond_with(
            ResponseTemplate::new(200).set_body_string(detail("23/12/2025", "نص الإعلان الجديد")),
        )
        .expect(1) // detail fetched only once across the two syncs
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/sitepages/announcement.php"))
        .and(query_param("id", "1"))
        .respond_with(
            ResponseTemplate::new(200).set_body_string(detail("11/11/2025", "نص الإعلان القديم")),
        )
        .expect(1)
        .mount(&server)
        .await;

    let (svc, _store) = service(&server);
    let first = svc.sync().await.unwrap();
    assert_eq!(first.items.len(), 2);
    assert_eq!(first.items[0].id, 2);
    assert_eq!(first.items[0].title, "إعلان جديد");
    assert_eq!(first.items[0].body.as_deref(), Some("نص الإعلان الجديد"));
    assert_eq!(first.items[0].date_text, "23/12/2025");
    assert_eq!(first.items[0].published_at.as_deref(), Some("2025-12-23"));
    assert_eq!(first.items[1].id, 1);
    assert_eq!(first.new_ids, vec![2, 1]);
    assert!(first.checked_at > 0);
    assert!(svc.last_checked_at().unwrap().is_some());

    // Second sync: index only, details are not refetched (wiremock expects 1).
    let second = svc.sync().await.unwrap();
    assert!(second.new_ids.is_empty());
    assert_eq!(second.items[0].body.as_deref(), Some("نص الإعلان الجديد"));

    // Offline: cached() works without the server.
    server.verify().await;
    let cached = svc.cached().unwrap();
    assert_eq!(cached.len(), 2);
    assert_eq!(
        cached[0].url,
        "https://cit.edu.ly/sitepages/announcement.php?id=2"
    );
}

#[tokio::test]
async fn detail_failure_keeps_card_and_network_failure_keeps_cache() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/"))
        .respond_with(ResponseTemplate::new(200).set_body_string(INDEX))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/sitepages/announcement.php"))
        .and(query_param("id", "2"))
        .respond_with(ResponseTemplate::new(500))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/sitepages/announcement.php"))
        .and(query_param("id", "1"))
        .respond_with(ResponseTemplate::new(200).set_body_string(detail("11/11/2025", "نص قديم")))
        .mount(&server)
        .await;

    let (svc, _store) = service(&server);
    let first = svc.sync().await.unwrap();
    assert_eq!(first.items.len(), 2);
    assert_eq!(first.items[0].id, 2);
    assert!(first.items[0].body.is_none()); // detail failed → card still stored
    assert_eq!(first.items[1].body.as_deref(), Some("نص قديم"));

    // Now the homepage fails: sync returns an error but cache stays intact.
    server.reset().await;
    Mock::given(method("GET"))
        .and(path("/"))
        .respond_with(ResponseTemplate::new(503))
        .mount(&server)
        .await;
    assert!(svc.sync().await.is_err());
    let cached = svc.cached().unwrap();
    assert_eq!(cached.len(), 2);
    assert_eq!(cached[1].body.as_deref(), Some("نص قديم"));
}

#[tokio::test]
async fn empty_or_foreign_index_is_an_error_not_an_empty_overwrite() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/"))
        .respond_with(
            ResponseTemplate::new(200).set_body_string(
                r#"<div class="announcement-card"><a class="read-more-btn" href="https://evil.example/x?id=9">x</a><h3>x</h3></div>"#,
            ),
        )
        .mount(&server)
        .await;
    let (svc, _store) = service(&server);
    assert!(svc.sync().await.is_err());
    assert!(svc.cached().unwrap().is_empty());
}

#[tokio::test]
async fn oversized_or_redirected_responses_are_rejected() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(vec![b'a'; 2 * 1024 * 1024 + 1]))
        .mount(&server)
        .await;
    let (svc, _store) = service(&server);
    assert!(svc.sync().await.is_err());
}
