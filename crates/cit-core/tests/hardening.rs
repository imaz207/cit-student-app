//! Phase 4 hardening tests: base URL validation, cookie sanitisation and
//! response size / content-type limits.

use std::time::Duration;

use cit_core::client::{validate_base_url, CitClient};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

#[test]
fn validates_portal_base_url() {
    assert_eq!(
        validate_base_url("https://erp.cit.edu.ly/").unwrap(),
        "https://erp.cit.edu.ly"
    );
    assert_eq!(
        validate_base_url("http://127.0.0.1:1234").unwrap(),
        "http://127.0.0.1:1234"
    );
    assert_eq!(
        validate_base_url("http://localhost:8080").unwrap(),
        "http://localhost:8080"
    );
    assert!(validate_base_url("http://erp.cit.edu.ly").is_err());
    assert!(validate_base_url("https://user:pass@erp.cit.edu.ly").is_err());
    assert!(validate_base_url("https://erp.cit.edu.ly/?x=1").is_err());
    assert!(validate_base_url("https://erp.cit.edu.ly/#frag").is_err());
    assert!(validate_base_url("not a url").is_err());
    assert!(CitClient::new("http://example.com").is_err());
}

#[test]
fn session_cookie_values_are_sanitized() {
    let client = CitClient::new("https://erp.cit.edu.ly").unwrap();
    client.set_session_cookie(Some("abc123".into()));
    assert_eq!(client.session_cookie().as_deref(), Some("abc123"));
    client.set_session_cookie(Some("bad\r\nX-Injected: 1".into()));
    assert_eq!(client.session_cookie(), None);
    client.set_session_cookie(Some("with;semicolon".into()));
    assert_eq!(client.session_cookie(), None);
    client.set_session_cookie(Some("x".repeat(300)));
    assert_eq!(client.session_cookie(), None);
}

#[tokio::test]
async fn rejects_oversized_or_non_image_profile_photos() {
    let server = MockServer::start().await;
    // HTML masquerading as a photo.
    Mock::given(method("GET"))
        .and(path("/resultab/html.jpg"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("content-type", "text/html")
                .set_body_string("<html></html>"),
        )
        .mount(&server)
        .await;
    // Oversized photo (exceeds the 5 MiB cap).
    Mock::given(method("GET"))
        .and(path("/resultab/big.jpg"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("content-type", "image/jpeg")
                .set_body_bytes(vec![0u8; 5 * 1024 * 1024 + 10]),
        )
        .mount(&server)
        .await;
    // Valid tiny PNG.
    Mock::given(method("GET"))
        .and(path("/resultab/ok.png"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("content-type", "image/png; charset=binary")
                .set_body_bytes(vec![137, 80, 78, 71]),
        )
        .mount(&server)
        .await;

    let client = CitClient::with_min_interval(server.uri(), Duration::ZERO).unwrap();
    assert!(client.fetch_photo("html.jpg").await.is_err());
    assert!(client.fetch_photo("big.jpg").await.is_err());
    let photo = client.fetch_photo("ok.png").await.unwrap();
    assert_eq!(photo.content_type, "image/png");
    assert_eq!(photo.bytes.len(), 4);
}

#[tokio::test]
async fn rejects_oversized_portal_pages() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/resultab/dashboard.php"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("content-type", "text/html")
                .set_body_bytes(vec![b'a'; 4 * 1024 * 1024 + 10]),
        )
        .mount(&server)
        .await;
    let client = CitClient::with_min_interval(server.uri(), Duration::ZERO).unwrap();
    client.set_session_cookie(Some("sess".into()));
    let err = client.fetch_dashboard().await.unwrap_err();
    assert!(err.to_string().contains("أكبر من الحد"), "{err}");
}
