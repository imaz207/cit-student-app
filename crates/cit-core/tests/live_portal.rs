//! Opt-in live smoke test against the real CIT portal.
//!
//! Never run automatically in CI and never uses the OS credential store:
//! credentials are read from environment variables and kept in memory only.
//!
//! Run explicitly with:
//!   $env:CIT_PORTAL_STUDENT_ID = "..."; $env:CIT_PORTAL_PASSWORD = "..."
//!   cargo test -p cit-core --test live_portal -- --ignored --nocapture

use std::sync::Arc;

use cit_core::client::DEFAULT_BASE_URL;
use cit_core::secrets::MemorySecretStore;
use cit_core::store::Store;
use cit_core::CitService;

fn env_first(names: &[&str]) -> String {
    for name in names {
        if let Ok(value) = std::env::var(name) {
            if !value.trim().is_empty() {
                return value;
            }
        }
    }
    String::new()
}

#[tokio::test]
#[ignore = "requires real portal credentials in CIT_PORTAL_STUDENT_ID and CIT_PORTAL_PASSWORD"]
async fn live_portal_login_sync_and_saved_login() {
    let student_id = env_first(&["CIT_PORTAL_STUDENT_ID", "CIT_STUDENT_ID"]);
    let password = env_first(&["CIT_PORTAL_PASSWORD", "CIT_PASSWORD"]);
    if student_id.is_empty() || password.is_empty() {
        eprintln!(
            "SKIPPED: set CIT_PORTAL_STUDENT_ID and CIT_PORTAL_PASSWORD to run the live portal test."
        );
        return;
    }
    let base_url = std::env::var("CIT_PORTAL_BASE_URL")
        .ok()
        .filter(|v| !v.trim().is_empty())
        .unwrap_or_else(|| DEFAULT_BASE_URL.to_string());

    let store = Arc::new(Store::open_in_memory().expect("in-memory store"));
    let secrets = Arc::new(MemorySecretStore::new());
    let service = CitService::with_base_url(store.clone(), secrets, base_url);

    let report = service
        .sign_in(&student_id, &password, None)
        .await
        .expect("portal sign-in request");
    assert!(
        report.error.is_none(),
        "portal login/sync failed: {:?}",
        report.error
    );
    assert_eq!(report.results.len(), 8, "all portal sections attempted");
    let account_id = report.account_id.clone();

    let cached = service.cached_data(&account_id).expect("cached data");
    assert!(
        cached.dashboard.is_some(),
        "dashboard snapshot should be cached after live login"
    );
    assert!(
        cached.timetable.is_some() && cached.courses.is_some(),
        "core academic snapshots should be cached after live login"
    );

    let second = service
        .sync_last(None)
        .await
        .expect("second sync request")
        .expect("remembered account");
    assert!(
        second.error.is_none(),
        "second live sync failed: {:?}",
        second.error
    );

    // Saved-account (one-click) login must also work without re-entering the
    // password in the UI; the password stays in the in-memory test store.
    service.sign_out().await.expect("sign out");
    let saved = service
        .sign_in_saved(&account_id, None)
        .await
        .expect("saved-account login request");
    assert!(
        saved.error.is_none(),
        "saved-account live login failed: {:?}",
        saved.error
    );

    eprintln!(
        "LIVE PORTAL OK: sections={} snapshots={} second_sync_sections={}",
        report.results.len(),
        cached.snapshots.len(),
        second.results.len()
    );
}
