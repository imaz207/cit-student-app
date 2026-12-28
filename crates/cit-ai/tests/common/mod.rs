//! Shared test helpers: cached data built from the real anonymized portal
//! fixtures, a recording tool backend and tiny temp-store helpers.

#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use serde_json::Value;

use cit_core::models::Section;
use cit_core::parsers::*;
use cit_core::secrets::MemorySecretStore;
use cit_core::service::{CachedData, SnapshotMeta};
use cit_core::store::{AccountRecord, SectionStatusRecord, Store};

use cit_ai::tools::{SyncToolOutcome, ToolBackend};

pub fn fixtures_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("tests")
        .join("fixtures")
}

pub fn read_fixture(name: &str) -> String {
    let path = fixtures_dir().join(name);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
}

/// Build a full [`CachedData`] from the anonymized real pages.
pub fn cached_from_fixtures() -> CachedData {
    let dashboard = parse_dashboard(&read_fixture("dashboard.html")).expect("dashboard");
    let timetable = parse_timetable(&read_fixture("timetable.html")).expect("timetable");
    let exams = parse_exams(&read_fixture("exams.html")).expect("exams");
    let courses = parse_courses(&read_fixture("courses.html")).expect("courses");
    let transcript = parse_transcript(&read_fixture("transcript.html")).expect("transcript");
    let plan = parse_plan(&read_fixture("plan.html")).expect("plan");
    let contact = parse_contact(&read_fixture("contact.html")).expect("contact");

    let now = cit_core::now_unix();
    let snapshots: Vec<SnapshotMeta> = Section::ALL
        .iter()
        .map(|s| SnapshotMeta {
            section: s.key().to_string(),
            fetched_at: now - 600,
            schema_version: 1,
        })
        .collect();
    let statuses: Vec<SectionStatusRecord> = Section::ALL
        .iter()
        .map(|s| SectionStatusRecord {
            section: s.key().to_string(),
            status: if *s == Section::Result {
                "blocked"
            } else {
                "fresh"
            }
            .to_string(),
            message: if *s == Section::Result {
                Some("النتيجة غير متاحة بعد — بانتظار تعبئة نموذج التقييم.".to_string())
            } else {
                None
            },
            updated_at: now - 600,
        })
        .collect();

    CachedData {
        account: Some(AccountRecord {
            account_id: "acc_test".to_string(),
            student_id: "999999999".to_string(),
            display_name: "طالب تجريبي".to_string(),
            department: Some(dashboard.profile.department.clone()),
            term: Some(dashboard.profile.term.clone()),
            created_at: now - 1000,
            last_used_at: now - 600,
        }),
        dashboard: Some(dashboard),
        timetable: Some(timetable),
        exams: Some(exams),
        courses: Some(courses),
        transcript: Some(transcript),
        plan: Some(plan),
        contact: Some(contact),
        result: None,
        statuses,
        snapshots,
        photo_data_url: None,
        last_synced_at: Some(now - 600),
    }
}

/// A [`ToolBackend`] backed by fixed cached data that records navigation and
/// sync calls.
pub struct RecordingBackend {
    pub data: CachedData,
    pub nav: Mutex<Vec<(String, Value)>>,
    pub sync_calls: AtomicUsize,
    pub sync_outcome: Mutex<SyncToolOutcome>,
    pub fail_sync: bool,
}

impl RecordingBackend {
    pub fn new(data: CachedData) -> Self {
        Self {
            data,
            nav: Mutex::new(Vec::new()),
            sync_calls: AtomicUsize::new(0),
            sync_outcome: Mutex::new(SyncToolOutcome {
                ok: true,
                message: "تم تحديث البيانات".into(),
                fresh_sections: vec!["dashboard".into(), "courses".into(), "exams".into()],
                failed_sections: vec![],
                blocked_sections: vec!["result".into()],
                error: None,
            }),
            fail_sync: false,
        }
    }

    pub fn nav_calls(&self) -> Vec<(String, Value)> {
        self.nav.lock().unwrap().clone()
    }
}

#[async_trait]
impl ToolBackend for RecordingBackend {
    async fn cached_data(&self) -> Result<CachedData, String> {
        Ok(self.data.clone())
    }

    async fn sync_now(&self) -> SyncToolOutcome {
        self.sync_calls.fetch_add(1, Ordering::SeqCst);
        self.sync_outcome.lock().unwrap().clone()
    }

    fn navigate(&self, screen: &str, params: Value) -> Result<(), String> {
        self.nav.lock().unwrap().push((screen.to_string(), params));
        Ok(())
    }
}

/// Fresh temporary store + memory secret store.
pub struct TestEnv {
    pub _dir: tempfile::TempDir,
    pub store: Arc<Store>,
    pub secrets: Arc<MemorySecretStore>,
}

pub fn test_env() -> TestEnv {
    let dir = tempfile::tempdir().expect("tempdir");
    let store = Arc::new(Store::open(&dir.path().join("cit.db")).expect("open store"));
    let secrets = Arc::new(MemorySecretStore::new());
    TestEnv {
        _dir: dir,
        store,
        secrets,
    }
}
