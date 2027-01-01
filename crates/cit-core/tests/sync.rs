//! End-to-end tests for `CitService` + `SyncEngine` against a mock portal
//! served by wiremock. All portal HTML comes from real fixtures.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use cit_core::client::CitClient;
use cit_core::models::Section;
use cit_core::secrets::{
    ai_key_secret_key, password_secret_key, session_secret_key, MemorySecretStore, SecretStore,
};
use cit_core::store::{AccountRecord, Store};
use cit_core::sync::{sha256_hex, SectionOutcome, SyncEngine, SyncEvent, SyncOptions};
use cit_core::{CitService, CoreError};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, Request, Respond, ResponseTemplate};

const DASHBOARD: &str = include_str!("../../../tests/fixtures/dashboard.html");
const TIMETABLE: &str = include_str!("../../../tests/fixtures/timetable.html");
const EXAMS: &str = include_str!("../../../tests/fixtures/exams.html");
const COURSES: &str = include_str!("../../../tests/fixtures/courses.html");
const TRANSCRIPT: &str = include_str!("../../../tests/fixtures/transcript.html");
const PLAN: &str = include_str!("../../../tests/fixtures/plan.html");
const CONTACT: &str = include_str!("../../../tests/fixtures/contact.html");
const RESULT: &str = include_str!("../../../tests/fixtures/result.html");
const LOGIN_PAGE: &str = include_str!("../../../tests/fixtures/login.html");

const STUDENT_ID: &str = "999999999";
const PASSWORD: &str = "test-password";

fn html(body: &str) -> ResponseTemplate {
    ResponseTemplate::new(200)
        .insert_header("content-type", "text/html; charset=utf-8")
        .set_body_string(body)
}

fn redirect(location: &str) -> ResponseTemplate {
    ResponseTemplate::new(302).insert_header("location", location)
}

async fn mount_page(server: &MockServer, p: &str, body: &str) {
    Mock::given(method("GET"))
        .and(path(p))
        .respond_with(html(body))
        .mount(server)
        .await;
}

/// Mount the full working portal: login, all pages, blocked result, photo.
async fn mount_portal(server: &MockServer) {
    Mock::given(method("POST"))
        .and(path("/resultab/index.php"))
        .respond_with(
            redirect("dashboard.php").insert_header("set-cookie", "PHPSESSID=session-1; path=/"),
        )
        .mount(server)
        .await;
    mount_page(server, "/resultab/dashboard.php", DASHBOARD).await;
    mount_page(server, "/resultab/timetable.php", TIMETABLE).await;
    mount_page(server, "/resultab/exams.php", EXAMS).await;
    mount_page(server, "/resultab/courses.php", COURSES).await;
    mount_page(server, "/resultab/transcript.php", TRANSCRIPT).await;
    mount_page(server, "/resultab/coursesplan.php", PLAN).await;
    mount_page(server, "/resultab/contact.php", CONTACT).await;
    Mock::given(method("GET"))
        .and(path("/resultab/result.php"))
        .respond_with(redirect("thisterm.php?blocked=1"))
        .mount(server)
        .await;
    Mock::given(method("GET"))
        .and(path("/resultab/admin/profilepics/erp-sample.png"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("content-type", "image/jpeg")
                .set_body_bytes(vec![0xFF, 0xD8, 0xFF, 0xD9]),
        )
        .mount(server)
        .await;
}

fn test_service(server: &MockServer) -> (CitService, Arc<Store>, Arc<MemorySecretStore>) {
    let store = Arc::new(Store::open_in_memory().expect("in-memory store"));
    let secrets = Arc::new(MemorySecretStore::new());
    let service = CitService::with_options(
        store.clone(),
        secrets.clone(),
        server.uri(),
        Duration::from_millis(0),
    );
    (service, store, secrets)
}

struct Seed {
    account_id: String,
    store: Arc<Store>,
    secrets: Arc<MemorySecretStore>,
}

fn seed_account(student_id: &str) -> Seed {
    let store = Arc::new(Store::open_in_memory().unwrap());
    let secrets = Arc::new(MemorySecretStore::new());
    let account_id = CitService::account_id_for(student_id);
    let now = cit_core::now_unix();
    store
        .upsert_account(&AccountRecord {
            account_id: account_id.clone(),
            student_id: student_id.to_string(),
            display_name: student_id.to_string(),
            department: None,
            term: None,
            created_at: now,
            last_used_at: now,
        })
        .unwrap();
    store.set_last_account_id(&account_id).unwrap();
    secrets
        .set(&password_secret_key(&account_id), PASSWORD)
        .unwrap();
    Seed {
        account_id,
        store,
        secrets,
    }
}

#[tokio::test]
async fn sign_in_syncs_everything_and_second_sync_is_unchanged() {
    let server = MockServer::start().await;
    mount_portal(&server).await;
    let (service, store, secrets) = test_service(&server);

    let events: Mutex<Vec<SyncEvent>> = Mutex::new(Vec::new());
    let progress = |ev: SyncEvent| events.lock().unwrap().push(ev);

    let report = service
        .sign_in(STUDENT_ID, PASSWORD, Some(&progress))
        .await
        .expect("sign in succeeds");

    assert!(
        report.error.is_none(),
        "unexpected fatal error: {:?}",
        report.error
    );
    assert!(!report.reauthenticated);
    assert_eq!(report.results.len(), 8);

    for section in Section::ALL {
        let r = report
            .result_for(section)
            .expect("section present in report");
        if section == Section::Result {
            assert!(matches!(r.outcome, SectionOutcome::Blocked { .. }));
        } else {
            match &r.outcome {
                SectionOutcome::Fresh { changed, .. } => {
                    assert!(changed, "{section:?} should be new")
                }
                other => panic!("{section:?} expected fresh, got {other:?}"),
            }
        }
    }

    // Progress events: 8 starts, 8 finishes, 1 final report.
    {
        let evs = events.lock().unwrap();
        let starts = evs
            .iter()
            .filter(|e| matches!(e, SyncEvent::SectionStarted { .. }))
            .count();
        let finishes = evs
            .iter()
            .filter(|e| matches!(e, SyncEvent::SectionFinished { .. }))
            .count();
        let done = evs
            .iter()
            .filter(|e| matches!(e, SyncEvent::Finished { .. }))
            .count();
        assert_eq!((starts, finishes, done), (8, 8, 1));
        assert!(matches!(evs.last(), Some(SyncEvent::Finished { .. })));
    }

    let account_id = CitService::account_id_for(STUDENT_ID);
    assert_eq!(report.account_id, account_id);

    // Secrets stored outside SQLite.
    assert_eq!(
        secrets
            .get(&password_secret_key(&account_id))
            .unwrap()
            .as_deref(),
        Some(PASSWORD)
    );
    assert_eq!(
        secrets
            .get(&session_secret_key(&account_id))
            .unwrap()
            .as_deref(),
        Some("session-1")
    );

    // Account row enriched from dashboard.
    let account = store.get_account(&account_id).unwrap().unwrap();
    assert_eq!(account.student_id, STUDENT_ID);
    assert_eq!(account.display_name, "طالب تجريبي");
    assert_eq!(account.department.as_deref(), Some("القسم العام"));
    assert_eq!(account.term.as_deref(), Some("خريف 2027/26"));
    assert_eq!(
        store.last_account_id().unwrap().as_deref(),
        Some(account_id.as_str())
    );

    // Typed cached data.
    let cached = service.cached_data(&account_id).unwrap();
    assert_eq!(
        cached.dashboard.as_ref().unwrap().profile.student_id,
        STUDENT_ID
    );
    assert_eq!(cached.timetable.as_ref().unwrap().days.len(), 6);
    assert_eq!(cached.exams.as_ref().unwrap().exams.len(), 6);
    assert_eq!(cached.courses.as_ref().unwrap().courses.len(), 6);
    assert_eq!(cached.transcript.as_ref().unwrap().terms.len(), 1);
    assert!(cached.plan.as_ref().unwrap().empty);
    assert_eq!(cached.contact.as_ref().unwrap().message_count, Some(0));
    assert!(
        cached.result.is_none(),
        "result is blocked, no snapshot yet"
    );
    assert!(cached
        .photo_data_url
        .as_deref()
        .unwrap()
        .starts_with("data:image/jpeg;base64,"));
    assert_eq!(
        cached.status_for(Section::Dashboard).unwrap().status,
        "fresh"
    );
    assert_eq!(
        cached.status_for(Section::Result).unwrap().status,
        "blocked"
    );
    assert!(cached
        .status_for(Section::Result)
        .unwrap()
        .message
        .is_some());
    assert_eq!(cached.snapshots.len(), 7);
    assert!(cached.last_synced_at.is_some());

    // Second sync: same content -> changed == false everywhere.
    let report2 = service
        .sync_last(None)
        .await
        .unwrap()
        .expect("last account exists");
    assert!(report2.error.is_none());
    for section in Section::ALL {
        let r = report2.result_for(section).unwrap();
        match &r.outcome {
            SectionOutcome::Fresh { changed, .. } => {
                assert!(!changed, "{section:?} should be unchanged")
            }
            SectionOutcome::Blocked { .. } => assert_eq!(section, Section::Result),
            other => panic!("unexpected outcome {other:?}"),
        }
    }
}

#[tokio::test]
async fn wrong_credentials_persist_nothing() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/resultab/index.php"))
        .respond_with(html(LOGIN_PAGE))
        .mount(&server)
        .await;
    let (service, store, secrets) = test_service(&server);

    let err = service
        .sign_in(STUDENT_ID, "wrong", None)
        .await
        .unwrap_err();
    assert!(matches!(err, CoreError::InvalidCredentials));
    assert_eq!(err.code(), "invalid_credentials");
    assert!(store.list_accounts().unwrap().is_empty());
    assert!(store.last_account_id().unwrap().is_none());
    let account_id = CitService::account_id_for(STUDENT_ID);
    assert!(secrets
        .get(&password_secret_key(&account_id))
        .unwrap()
        .is_none());
    assert!(secrets
        .get(&session_secret_key(&account_id))
        .unwrap()
        .is_none());
}

async fn login_response_error(status: u16, content_type: &str, body: &str) -> CoreError {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/resultab/index.php"))
        .respond_with(
            ResponseTemplate::new(status)
                .insert_header("content-type", content_type)
                .set_body_string(body),
        )
        .mount(&server)
        .await;
    let (service, store, secrets) = test_service(&server);
    let err = service
        .sign_in(STUDENT_ID, PASSWORD, None)
        .await
        .unwrap_err();
    assert!(store.list_accounts().unwrap().is_empty());
    let account_id = CitService::account_id_for(STUDENT_ID);
    assert!(secrets
        .get(&password_secret_key(&account_id))
        .unwrap()
        .is_none());
    assert!(secrets
        .get(&session_secret_key(&account_id))
        .unwrap()
        .is_none());
    err
}

#[tokio::test]
async fn login_errors_are_classified_beyond_bad_credentials() {
    // Portal maintenance (503 page and 200 maintenance page).
    let err = login_response_error(
        503,
        "text/html; charset=utf-8",
        "<html><body><h1>Website under maintenance</h1></body></html>",
    )
    .await;
    assert!(matches!(err, CoreError::PortalMaintenance));
    assert_eq!(err.code(), "portal_maintenance");

    let err = login_response_error(
        200,
        "text/html; charset=utf-8",
        "<html><body>الموقع تحت الصيانة حالياً</body></html>",
    )
    .await;
    assert!(matches!(err, CoreError::PortalMaintenance));
    assert_eq!(err.code(), "portal_maintenance");

    // WAF / security challenge pages (403 and 200).
    let err = login_response_error(
        403,
        "text/html",
        "<html><title>Attention Required! | Cloudflare</title><body>Just a moment...</body></html>",
    )
    .await;
    assert!(matches!(err, CoreError::PortalSecurityChallenge));
    assert_eq!(err.code(), "portal_security_challenge");

    let err = login_response_error(
        200,
        "text/html",
        "<html><body>Checking your browser before accessing the site</body></html>",
    )
    .await;
    assert!(matches!(err, CoreError::PortalSecurityChallenge));
    assert_eq!(err.code(), "portal_security_challenge");

    // Unexpected HTML (no login form) and non-HTML body.
    let err = login_response_error(
        200,
        "text/html; charset=utf-8",
        "<html><body><h1>Welcome</h1></body></html>",
    )
    .await;
    assert!(matches!(err, CoreError::UnexpectedPortalResponse));
    assert_eq!(err.code(), "portal_unexpected");

    let err = login_response_error(200, "application/json", r#"{"status":"ok"}"#).await;
    assert!(matches!(err, CoreError::UnexpectedPortalResponse));
    assert_eq!(err.code(), "portal_unexpected");

    // Server-side errors / unavailable service.
    let err = login_response_error(500, "text/plain", "Internal Server Error").await;
    assert!(matches!(err, CoreError::PortalUnavailable { status: 500 }));
    assert_eq!(err.code(), "portal_unavailable");

    let err = login_response_error(502, "text/html", "<html>Bad Gateway</html>").await;
    assert!(matches!(err, CoreError::PortalUnavailable { status: 502 }));
    assert_eq!(err.code(), "portal_unavailable");

    // Wrong credentials still render the login form and keep their own code.
    let err = login_response_error(200, "text/html; charset=utf-8", LOGIN_PAGE).await;
    assert!(matches!(err, CoreError::InvalidCredentials));
    assert_eq!(err.code(), "invalid_credentials");
}

#[tokio::test]
async fn login_redirect_without_session_is_not_bad_credentials() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/resultab/index.php"))
        .respond_with(redirect("dashboard.php"))
        .mount(&server)
        .await;
    let client = CitClient::with_min_interval(server.uri(), Duration::ZERO).unwrap();
    let err = client.login(STUDENT_ID, PASSWORD).await.unwrap_err();
    assert!(matches!(err, CoreError::UnexpectedPortalResponse));
    assert_eq!(err.code(), "portal_unexpected");
    assert!(client.session_cookie().is_none());
}

#[tokio::test]
async fn empty_inputs_are_rejected_without_network() {
    let server = MockServer::start().await;
    let (service, _store, _secrets) = test_service(&server);
    assert!(matches!(
        service.sign_in("  ", "x", None).await,
        Err(CoreError::InvalidCredentials)
    ));
    assert!(matches!(
        service.sign_in("123", "", None).await,
        Err(CoreError::InvalidCredentials)
    ));
}

#[tokio::test]
async fn session_expiry_triggers_one_relogin_and_retry() {
    let server = MockServer::start().await;
    let seed = seed_account(STUDENT_ID);
    seed.secrets
        .set(&session_secret_key(&seed.account_id), "expired-session")
        .unwrap();

    // First dashboard request: session expired.
    Mock::given(method("GET"))
        .and(path("/resultab/dashboard.php"))
        .respond_with(redirect("index.php"))
        .up_to_n_times(1)
        .with_priority(1)
        .mount(&server)
        .await;
    // Re-login returns a fresh session.
    Mock::given(method("POST"))
        .and(path("/resultab/index.php"))
        .respond_with(
            redirect("dashboard.php").insert_header("set-cookie", "PHPSESSID=session-2; path=/"),
        )
        .expect(1)
        .mount(&server)
        .await;
    mount_page(&server, "/resultab/dashboard.php", DASHBOARD).await;
    mount_page(&server, "/resultab/timetable.php", TIMETABLE).await;
    mount_page(&server, "/resultab/exams.php", EXAMS).await;
    mount_page(&server, "/resultab/courses.php", COURSES).await;
    mount_page(&server, "/resultab/transcript.php", TRANSCRIPT).await;
    mount_page(&server, "/resultab/coursesplan.php", PLAN).await;
    mount_page(&server, "/resultab/contact.php", CONTACT).await;
    Mock::given(method("GET"))
        .and(path("/resultab/result.php"))
        .respond_with(redirect("thisterm.php?blocked=1"))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/resultab/admin/profilepics/erp-sample.png"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("content-type", "image/jpeg")
                .set_body_bytes(vec![1, 2, 3]),
        )
        .mount(&server)
        .await;

    let service = CitService::with_options(
        seed.store.clone(),
        seed.secrets.clone(),
        server.uri(),
        Duration::from_millis(0),
    );
    let events: Mutex<Vec<SyncEvent>> = Mutex::new(Vec::new());
    let progress = |ev: SyncEvent| events.lock().unwrap().push(ev);

    let report = service
        .sync_now(&seed.account_id, Some(&progress))
        .await
        .unwrap();
    assert!(report.error.is_none(), "error: {:?}", report.error);
    assert!(report.reauthenticated);
    assert!(matches!(
        report.result_for(Section::Dashboard).unwrap().outcome,
        SectionOutcome::Fresh { changed: true, .. }
    ));
    assert_eq!(
        seed.secrets
            .get(&session_secret_key(&seed.account_id))
            .unwrap()
            .as_deref(),
        Some("session-2"),
        "new session cookie must be persisted"
    );
    assert!(events
        .lock()
        .unwrap()
        .iter()
        .any(|e| matches!(e, SyncEvent::Reauthenticated)));

    // The stale "expired" mock is exhausted; further sync uses the new cookie.
    let report2 = service.sync_now(&seed.account_id, None).await.unwrap();
    assert!(report2.error.is_none());
    assert!(!report2.reauthenticated);
}

#[tokio::test]
async fn expired_session_without_password_fails_and_keeps_cache() {
    let server = MockServer::start().await;
    let seed = seed_account(STUDENT_ID);
    seed.secrets
        .delete(&password_secret_key(&seed.account_id))
        .unwrap();
    seed.secrets
        .set(&session_secret_key(&seed.account_id), "expired")
        .unwrap();

    // Existing cached dashboard snapshot that must survive.
    let old_payload = r#"{"profile":{"fullName":"قديم","studentId":"999999999"}}"#.to_string();
    seed.store
        .save_snapshot(
            &seed.account_id,
            "dashboard",
            &old_payload,
            1,
            1000,
            &sha256_hex(old_payload.as_bytes()),
        )
        .unwrap();

    Mock::given(method("GET"))
        .and(path("/resultab/dashboard.php"))
        .respond_with(redirect("index.php"))
        .mount(&server)
        .await;

    let service = CitService::with_options(
        seed.store.clone(),
        seed.secrets.clone(),
        server.uri(),
        Duration::from_millis(0),
    );
    let report = service.sync_now(&seed.account_id, None).await.unwrap();
    let err = report.error.as_ref().expect("fatal error");
    assert_eq!(err.code, "session_expired");
    assert!(matches!(
        report.result_for(Section::Dashboard).unwrap().outcome,
        SectionOutcome::Failed { ref code, .. } if code == "session_expired"
    ));
    // Remaining sections were not attempted.
    assert_eq!(report.results.len(), 1);
    // Cached data survives.
    let snap = seed
        .store
        .get_snapshot(&seed.account_id, "dashboard")
        .unwrap()
        .unwrap();
    assert_eq!(snap.payload_json, old_payload);
    assert_eq!(
        service
            .cached_data(&seed.account_id)
            .unwrap()
            .status_for(Section::Dashboard)
            .unwrap()
            .status,
        "failed"
    );
}

#[tokio::test]
async fn partial_failure_keeps_previous_snapshot_and_continues() {
    let server = MockServer::start().await;
    let seed = seed_account(STUDENT_ID);
    seed.secrets
        .set(&session_secret_key(&seed.account_id), "valid-session")
        .unwrap();

    let old_exams = r#"{"term":"فصل قديم","exams":[{"dayLabel":"اليوم 1","courseCode":"ع1","courseName":"مقرر قديم"}]}"#;
    let old_hash = sha256_hex(old_exams.as_bytes());
    seed.store
        .save_snapshot(&seed.account_id, "exams", old_exams, 1, 1000, &old_hash)
        .unwrap();

    mount_page(&server, "/resultab/dashboard.php", DASHBOARD).await;
    mount_page(&server, "/resultab/timetable.php", TIMETABLE).await;
    Mock::given(method("GET"))
        .and(path("/resultab/exams.php"))
        .respond_with(ResponseTemplate::new(500))
        .mount(&server)
        .await;
    mount_page(&server, "/resultab/courses.php", COURSES).await;
    mount_page(&server, "/resultab/transcript.php", TRANSCRIPT).await;
    mount_page(&server, "/resultab/coursesplan.php", PLAN).await;
    mount_page(&server, "/resultab/contact.php", CONTACT).await;
    Mock::given(method("GET"))
        .and(path("/resultab/result.php"))
        .respond_with(redirect("thisterm.php?blocked=1"))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/resultab/admin/profilepics/erp-sample.png"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("content-type", "image/jpeg")
                .set_body_bytes(vec![1]),
        )
        .mount(&server)
        .await;
    // Login must NOT be attempted when the session is valid.
    Mock::given(method("POST"))
        .and(path("/resultab/index.php"))
        .respond_with(redirect("dashboard.php"))
        .expect(0)
        .mount(&server)
        .await;

    let service = CitService::with_options(
        seed.store.clone(),
        seed.secrets.clone(),
        server.uri(),
        Duration::from_millis(0),
    );
    let report = service.sync_now(&seed.account_id, None).await.unwrap();

    assert!(
        report.error.is_none(),
        "single section failure is not fatal"
    );
    assert!(!report.reauthenticated);
    match &report.result_for(Section::Exams).unwrap().outcome {
        SectionOutcome::Failed { code, message } => {
            assert_eq!(code, "http");
            assert!(message.contains("500"));
        }
        other => panic!("expected exams failure, got {other:?}"),
    }
    // Sections after exams still synced.
    assert!(matches!(
        report.result_for(Section::Courses).unwrap().outcome,
        SectionOutcome::Fresh { changed: true, .. }
    ));
    assert!(matches!(
        report.result_for(Section::Result).unwrap().outcome,
        SectionOutcome::Blocked { .. }
    ));

    // Old exams snapshot is untouched.
    let snap = seed
        .store
        .get_snapshot(&seed.account_id, "exams")
        .unwrap()
        .unwrap();
    assert_eq!(snap.payload_json, old_exams);
    assert_eq!(snap.content_hash, old_hash);
    assert_eq!(snap.fetched_at, 1000);

    let cached = service.cached_data(&seed.account_id).unwrap();
    assert_eq!(
        cached.exams.as_ref().unwrap().exams[0].course_name,
        "مقرر قديم"
    );
    assert_eq!(cached.status_for(Section::Exams).unwrap().status, "failed");
    assert!(cached.status_for(Section::Exams).unwrap().message.is_some());
    assert_eq!(
        cached.status_for(Section::Dashboard).unwrap().status,
        "fresh"
    );
}

#[tokio::test]
async fn blocked_result_keeps_previous_available_result() {
    let server = MockServer::start().await;
    let seed = seed_account(STUDENT_ID);
    seed.secrets
        .set(&session_secret_key(&seed.account_id), "valid-session")
        .unwrap();
    let old_result = r#"{"title":"نتيجة سابقة","excerpt":"قديم"}"#;
    seed.store
        .save_snapshot(
            &seed.account_id,
            "result",
            old_result,
            1,
            1000,
            &sha256_hex(old_result.as_bytes()),
        )
        .unwrap();

    mount_page(&server, "/resultab/dashboard.php", DASHBOARD).await;
    mount_page(&server, "/resultab/timetable.php", TIMETABLE).await;
    mount_page(&server, "/resultab/exams.php", EXAMS).await;
    mount_page(&server, "/resultab/courses.php", COURSES).await;
    mount_page(&server, "/resultab/transcript.php", TRANSCRIPT).await;
    mount_page(&server, "/resultab/coursesplan.php", PLAN).await;
    mount_page(&server, "/resultab/contact.php", CONTACT).await;
    Mock::given(method("GET"))
        .and(path("/resultab/result.php"))
        .respond_with(redirect("thisterm.php?blocked=1"))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/resultab/admin/profilepics/erp-sample.png"))
        .respond_with(ResponseTemplate::new(404))
        .mount(&server)
        .await;

    let service = CitService::with_options(
        seed.store.clone(),
        seed.secrets.clone(),
        server.uri(),
        Duration::from_millis(0),
    );
    let report = service.sync_now(&seed.account_id, None).await.unwrap();
    assert!(matches!(
        report.result_for(Section::Result).unwrap().outcome,
        SectionOutcome::Blocked { .. }
    ));
    let cached = service.cached_data(&seed.account_id).unwrap();
    assert_eq!(cached.result.as_ref().unwrap().title, "نتيجة سابقة");
    assert_eq!(
        cached.status_for(Section::Result).unwrap().status,
        "blocked"
    );
}

#[tokio::test]
async fn result_available_is_cached_and_photo_can_be_disabled() {
    let server = MockServer::start().await;
    mount_portal(&server).await;
    // Unmount-like override: a higher priority mock for result returning the page.
    Mock::given(method("GET"))
        .and(path("/resultab/result.php"))
        .respond_with(html(RESULT))
        .with_priority(1)
        .mount(&server)
        .await;
    // Photo must never be requested when fetch_photo = false.
    Mock::given(method("GET"))
        .and(path("/resultab/admin/profilepics/erp-sample.png"))
        .respond_with(ResponseTemplate::new(200))
        .expect(0)
        .mount(&server)
        .await;

    let store = Arc::new(Store::open_in_memory().unwrap());
    let secrets = Arc::new(MemorySecretStore::new());
    let service = CitService::with_options(
        store.clone(),
        secrets,
        server.uri(),
        Duration::from_millis(0),
    )
    .with_sync_options(SyncOptions { fetch_photo: false });

    let report = service.sign_in(STUDENT_ID, PASSWORD, None).await.unwrap();
    assert!(report.error.is_none());
    assert!(matches!(
        report.result_for(Section::Result).unwrap().outcome,
        SectionOutcome::Fresh { changed: true, .. }
    ));

    let account_id = CitService::account_id_for(STUDENT_ID);
    let cached = service.cached_data(&account_id).unwrap();
    let result = cached.result.as_ref().expect("result cached");
    assert_eq!(result.title, "نتيجة الفصل — خريف 2027/26");
    assert!(result.excerpt.contains("أسس رياضة"));
    assert_eq!(cached.status_for(Section::Result).unwrap().status, "fresh");
    assert!(cached.photo_data_url.is_none());
    assert!(store.get_photo(&account_id).unwrap().is_none());
}

#[tokio::test]
async fn network_failure_is_fatal_and_cache_remains_readable() {
    // Reserve a port, then drop the listener so connections are refused.
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    drop(listener);

    let seed = seed_account(STUDENT_ID);
    let old =
        r#"{"profile":{"fullName":"محفوظ","studentId":"999999999","department":"","term":""}}"#;
    seed.store
        .save_snapshot(
            &seed.account_id,
            "dashboard",
            old,
            1,
            500,
            &sha256_hex(old.as_bytes()),
        )
        .unwrap();
    seed.secrets
        .set(&session_secret_key(&seed.account_id), "x")
        .unwrap();

    let service = CitService::with_options(
        seed.store.clone(),
        seed.secrets.clone(),
        format!("http://127.0.0.1:{port}"),
        Duration::from_millis(0),
    );
    let report = service.sync_now(&seed.account_id, None).await.unwrap();
    let err = report.error.as_ref().expect("network error is fatal");
    assert_eq!(err.code, "network");
    // Sync stopped at the first section.
    assert_eq!(report.results.len(), 1);
    assert!(matches!(
        report.result_for(Section::Dashboard).unwrap().outcome,
        SectionOutcome::Failed { ref code, .. } if code == "network"
    ));

    // Cached data is still served from SQLite (offline fallback).
    let startup = service.startup_state().unwrap();
    assert_eq!(
        startup.account_id.as_deref(),
        Some(seed.account_id.as_str())
    );
    let cached = startup.cached.unwrap();
    assert_eq!(
        cached.dashboard.as_ref().unwrap().profile.full_name,
        "محفوظ"
    );
    assert!(!cached.is_empty());
}

#[tokio::test]
async fn sign_out_and_forget_account_clear_the_right_things() {
    let server = MockServer::start().await;
    mount_portal(&server).await;
    Mock::given(method("GET"))
        .and(path("/resultab/logout.php"))
        .respond_with(redirect("index.php"))
        .expect(1)
        .mount(&server)
        .await;
    let (service, store, secrets) = test_service(&server);

    let report = service.sign_in(STUDENT_ID, PASSWORD, None).await.unwrap();
    let account_id = report.account_id.clone();

    service.sign_out().await.unwrap();
    assert!(store.last_account_id().unwrap().is_none());
    assert!(secrets
        .get(&session_secret_key(&account_id))
        .unwrap()
        .is_none());
    // Password + account + cache remain for one-click sign-in.
    assert_eq!(
        secrets
            .get(&password_secret_key(&account_id))
            .unwrap()
            .as_deref(),
        Some(PASSWORD)
    );
    assert!(store.get_account(&account_id).unwrap().is_some());
    assert!(store
        .get_snapshot(&account_id, "dashboard")
        .unwrap()
        .is_some());

    service.forget_account(&account_id).unwrap();
    assert!(store.get_account(&account_id).unwrap().is_none());
    assert!(store
        .get_snapshot(&account_id, "dashboard")
        .unwrap()
        .is_none());
    assert!(store.get_photo(&account_id).unwrap().is_none());
    assert!(secrets
        .get(&password_secret_key(&account_id))
        .unwrap()
        .is_none());
    let cached = service.cached_data(&account_id).unwrap();
    assert!(cached.account.is_none());
    assert!(cached.snapshots.is_empty());
}

#[tokio::test]
async fn startup_state_without_account_is_empty() {
    let store = Arc::new(Store::open_in_memory().unwrap());
    let secrets = Arc::new(MemorySecretStore::new());
    let service = CitService::with_options(store, secrets, "http://127.0.0.1:1", Duration::ZERO);
    let state = service.startup_state().unwrap();
    assert!(state.account_id.is_none());
    assert!(state.cached.is_none());
    assert!(service.sync_last(None).await.unwrap().is_none());
}

#[test]
fn ai_keys_live_in_secret_store() {
    let store = Arc::new(Store::open_in_memory().unwrap());
    let secrets = Arc::new(MemorySecretStore::new());
    let service =
        CitService::with_options(store, secrets.clone(), "http://127.0.0.1:1", Duration::ZERO);

    service.save_ai_key("token-harbor", "sk-test-123").unwrap();
    assert_eq!(
        service.load_ai_key("token-harbor").unwrap().as_deref(),
        Some("sk-test-123")
    );
    assert_eq!(
        secrets
            .get(&ai_key_secret_key("token-harbor"))
            .unwrap()
            .as_deref(),
        Some("sk-test-123")
    );
    // Empty value deletes the key.
    service.save_ai_key("token-harbor", "   ").unwrap();
    assert!(service.load_ai_key("token-harbor").unwrap().is_none());
    service.save_ai_key("token-harbor", "k2").unwrap();
    service.delete_ai_key("token-harbor").unwrap();
    assert!(service.load_ai_key("token-harbor").unwrap().is_none());
}

/// A custom responder used to prove requests carry the session cookie.
struct RequireCookie(&'static str);

impl Respond for RequireCookie {
    fn respond(&self, request: &Request) -> ResponseTemplate {
        let ok = request
            .headers
            .get("cookie")
            .and_then(|v| v.to_str().ok())
            .is_some_and(|v| v.contains(&format!("PHPSESSID={}", self.0)));
        if ok {
            html(DASHBOARD)
        } else {
            redirect("index.php")
        }
    }
}

#[tokio::test]
async fn client_sends_cookie_and_detects_expired_session() {
    use cit_core::CitClient;

    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/resultab/dashboard.php"))
        .respond_with(RequireCookie("good-session"))
        .mount(&server)
        .await;

    let client = CitClient::with_min_interval(server.uri(), Duration::ZERO).unwrap();
    // No cookie -> redirect to index.php -> SessionExpired.
    let err = client.fetch_dashboard().await.unwrap_err();
    assert!(matches!(err, CoreError::SessionExpired));
    // With the right cookie it parses fine.
    client.set_session_cookie(Some("good-session".to_string()));
    let d = client.fetch_dashboard().await.unwrap();
    assert_eq!(d.profile.student_id, STUDENT_ID);
    // Wrong cookie -> SessionExpired again.
    client.set_session_cookie(Some("bad".to_string()));
    assert!(matches!(
        client.fetch_dashboard().await.unwrap_err(),
        CoreError::SessionExpired
    ));
}

#[tokio::test]
async fn sign_in_saved_uses_stored_password() {
    let server = MockServer::start().await;
    mount_portal(&server).await;
    let (service, store, secrets) = test_service(&server);

    // Saved account with a stored password and no session cookie.
    let account_id = CitService::account_id_for(STUDENT_ID);
    let now = cit_core::now_unix();
    store
        .upsert_account(&AccountRecord {
            account_id: account_id.clone(),
            student_id: STUDENT_ID.to_string(),
            display_name: STUDENT_ID.to_string(),
            department: None,
            term: None,
            created_at: now,
            last_used_at: now,
        })
        .unwrap();
    secrets
        .set(&password_secret_key(&account_id), PASSWORD)
        .unwrap();

    let report = service.sign_in_saved(&account_id, None).await.unwrap();
    assert!(
        report.error.is_none(),
        "unexpected error: {:?}",
        report.error
    );
    assert_eq!(report.account_id, account_id);
    assert_eq!(report.results.len(), 8);
    assert_eq!(
        store.last_account_id().unwrap().as_deref(),
        Some(account_id.as_str())
    );

    // Unknown accounts and accounts without a stored password are rejected.
    let err = service
        .sign_in_saved("acc_0000000000000000", None)
        .await
        .unwrap_err();
    assert!(matches!(err, CoreError::Other(_)));
    secrets.delete(&password_secret_key(&account_id)).unwrap();
    let err = service.sign_in_saved(&account_id, None).await.unwrap_err();
    assert!(matches!(err, CoreError::Other(_)));
}

#[tokio::test]
async fn sync_after_deletion_does_not_resurrect_account_or_snapshots() {
    let server = MockServer::start().await;
    mount_portal(&server).await;
    let (service, store, secrets) = test_service(&server);
    let report = service.sign_in(STUDENT_ID, PASSWORD, None).await.unwrap();
    assert!(report.error.is_none());
    let account_id = CitService::account_id_for(STUDENT_ID);
    let conv = store.create_conversation(&account_id, "محادثة").unwrap();
    service.forget_account(&account_id).unwrap();
    assert!(store.get_account(&account_id).unwrap().is_none());

    // A sync that was already in flight (here simulated by running the engine
    // with the deleted account id) must not recreate the account or any
    // account-scoped rows.
    let client = CitClient::with_min_interval(server.uri(), Duration::ZERO).unwrap();
    client.set_session_cookie(Some("session-1".into()));
    let engine = SyncEngine::with_options(&store, secrets.as_ref(), SyncOptions::default());
    let report = engine.sync_account(&client, &account_id, None, None).await;
    assert!(
        report.error.is_none(),
        "unexpected error: {:?}",
        report.error
    );

    assert!(store.get_account(&account_id).unwrap().is_none());
    assert!(store.get_all_snapshots(&account_id).unwrap().is_empty());
    assert!(store.get_section_statuses(&account_id).unwrap().is_empty());
    assert!(store.get_photo(&account_id).unwrap().is_none());
    assert_eq!(
        store.meta_get(&format!("photo_path:{account_id}")).unwrap(),
        None
    );
    assert!(store.list_conversations(&account_id).unwrap().is_empty());
    assert!(store.get_conversation(&conv.id).unwrap().is_none());
    assert!(store.list_chat_messages(&conv.id).unwrap().is_empty());
    assert_ne!(
        store.last_account_id().unwrap().as_deref(),
        Some(account_id.as_str())
    );
}
