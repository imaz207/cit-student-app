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
use cit_core::secrets::{password_secret_key, session_secret_key, MemorySecretStore, SecretStore};
use cit_core::store::Store;
use cit_core::sync::{SectionOutcome, SyncReport};
use cit_core::CitService;

fn outcome_counts(report: &SyncReport) -> (usize, usize, usize, usize) {
    let mut fresh = 0;
    let mut blocked = 0;
    let mut unavailable = 0;
    let mut failed = 0;
    for result in &report.results {
        match &result.outcome {
            SectionOutcome::Fresh { .. } => fresh += 1,
            SectionOutcome::Blocked { .. } => blocked += 1,
            SectionOutcome::Unavailable { .. } => unavailable += 1,
            SectionOutcome::Failed { .. } => failed += 1,
        }
    }
    (fresh, blocked, unavailable, failed)
}

fn assert_full_report(report: &SyncReport, label: &str) -> (usize, usize, usize, usize) {
    assert!(
        report.error.is_none(),
        "{label}: fatal sync error: {:?}",
        report.error
    );
    assert_eq!(
        report.results.len(),
        8,
        "{label}: expected all 8 portal sections"
    );
    let counts = outcome_counts(report);
    assert!(counts.0 >= 1, "{label}: no section returned fresh data");
    assert_eq!(
        counts.3,
        0,
        "{label}: one or more sections failed: {:?}",
        report
            .results
            .iter()
            .filter(|r| matches!(r.outcome, SectionOutcome::Failed { .. }))
            .map(|r| (&r.section, &r.outcome))
            .collect::<Vec<_>>()
    );
    counts
}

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
    let service = CitService::with_base_url(store.clone(), secrets.clone(), base_url);

    let report = service
        .sign_in(&student_id, &password, None)
        .await
        .expect("portal sign-in request");
    let first_counts = assert_full_report(&report, "first login/sync");
    let account_id = report.account_id.clone();
    assert_eq!(
        account_id,
        CitService::account_id_for(&student_id),
        "account id should derive from the signed-in student id"
    );

    let password_key = password_secret_key(&account_id);
    let session_key = session_secret_key(&account_id);
    assert_eq!(
        store.last_account_id().unwrap().as_deref(),
        Some(account_id.as_str())
    );
    assert!(
        secrets.get(&password_key).unwrap().as_deref() == Some(password.as_str()),
        "saved password should be in the in-memory secret store"
    );
    assert!(
        secrets.get(&session_key).unwrap().is_some(),
        "portal session should be stored after login"
    );
    assert_eq!(store.list_accounts().unwrap().len(), 1);

    let cached = service.cached_data(&account_id).expect("cached data");
    let dashboard = cached
        .dashboard
        .as_ref()
        .expect("dashboard snapshot should be cached after live login");
    assert!(
        !dashboard.profile.full_name.trim().is_empty(),
        "student name should be fetched from the dashboard"
    );
    assert!(
        dashboard.profile.student_id.trim() == student_id.trim(),
        "dashboard should belong to the signed-in student"
    );
    assert!(
        cached.timetable.is_some()
            || cached.exams.is_some()
            || cached.courses.is_some()
            || cached.transcript.is_some(),
        "academic snapshots should be cached after live login"
    );
    assert!(
        cached.snapshots.len() >= 2,
        "expected multiple cached snapshots"
    );
    assert!(
        cached.statuses.len() >= 7,
        "expected section statuses to be recorded"
    );
    let first_snapshot_count = cached.snapshots.len();

    let second = service
        .sync_last(None)
        .await
        .expect("second sync request")
        .expect("remembered account");
    let second_counts = assert_full_report(&second, "second sync");
    assert_eq!(second.account_id, account_id);
    assert_eq!(
        store.list_accounts().unwrap().len(),
        1,
        "second sync must not duplicate accounts"
    );
    let cached_after_second = service.cached_data(&account_id).expect("cached data");
    assert_eq!(
        cached_after_second.snapshots.len(),
        first_snapshot_count,
        "second sync must replace snapshots, not append duplicates"
    );
    let changed_on_second = second
        .results
        .iter()
        .filter(|r| matches!(r.outcome, SectionOutcome::Fresh { changed: true, .. }))
        .count();

    // Logout clears the local session/last-account while keeping the account
    // row, cached data and saved password for one-click login.
    service.sign_out().await.expect("sign out");
    assert_eq!(store.last_account_id().unwrap(), None);
    assert_eq!(secrets.get(&session_key).unwrap(), None);
    assert!(secrets.get(&password_key).unwrap().as_deref() == Some(password.as_str()));
    assert_eq!(store.list_accounts().unwrap().len(), 1);
    let cached_while_signed_out = service.cached_data(&account_id).expect("cached data");
    assert!(cached_while_signed_out.dashboard.is_some());
    assert_eq!(
        cached_while_signed_out.snapshots.len(),
        first_snapshot_count
    );

    // Saved-account (one-click) login must also work without re-entering the
    // password in the UI; the password stays in the in-memory test store.
    let saved = service
        .sign_in_saved(&account_id, None)
        .await
        .expect("saved-account login request");
    let saved_counts = assert_full_report(&saved, "saved-account login");
    assert_eq!(saved.account_id, account_id);
    assert_eq!(
        store.last_account_id().unwrap().as_deref(),
        Some(account_id.as_str())
    );
    assert!(
        secrets.get(&session_key).unwrap().is_some(),
        "saved-account login should establish a new portal session"
    );
    assert!(secrets.get(&password_key).unwrap().as_deref() == Some(password.as_str()));
    let cached_after_saved = service.cached_data(&account_id).expect("cached data");
    assert!(cached_after_saved.dashboard.is_some());
    assert_eq!(cached_after_saved.snapshots.len(), first_snapshot_count);
    assert_eq!(store.list_accounts().unwrap().len(), 1);

    // Clean up the remote session after verifying the saved login.
    service.sign_out().await.expect("final sign out");
    assert_eq!(store.last_account_id().unwrap(), None);
    assert_eq!(secrets.get(&session_key).unwrap(), None);
    assert_eq!(store.list_accounts().unwrap().len(), 1);

    eprintln!(
        "LIVE PORTAL OK: first(fresh={},blocked={},unavailable={}) snapshots={} second(fresh={},blocked={},unavailable={},changed={}) saved(fresh={},blocked={},unavailable={})",
        first_counts.0,
        first_counts.1,
        first_counts.2,
        first_snapshot_count,
        second_counts.0,
        second_counts.1,
        second_counts.2,
        changed_on_second,
        saved_counts.0,
        saved_counts.1,
        saved_counts.2
    );
}
