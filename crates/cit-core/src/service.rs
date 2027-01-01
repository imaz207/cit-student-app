//! High-level application service used by the desktop app and the dev CLI.
//!
//! It wires together [`Store`], [`SecretStore`], [`CitClient`] and
//! [`SyncEngine`] and exposes coarse operations: sign in, sync, read cache,
//! sign out, forget account.

use std::sync::Arc;
use std::time::Duration;

use base64::Engine as _;
use serde::{Deserialize, Serialize};
use zeroize::Zeroize;

use crate::client::{CitClient, DEFAULT_BASE_URL};
use crate::error::CoreError;
use crate::models::*;
use crate::now_unix;
use crate::secrets::{
    ai_key_secret_key, password_secret_key, session_secret_key, Credentials, SecretStore,
};
use crate::store::{AccountRecord, SectionStatusRecord, Store};
use crate::sync::{ProgressFn, SectionOutcome, SyncEngine, SyncOptions, SyncReport};

/// Metadata about one cached section.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotMeta {
    pub section: String,
    pub fetched_at: i64,
    pub schema_version: u32,
}

/// Everything cached locally for an account, already typed and ready for the
/// UI or the AI context builder. Missing sections are `None` (never synced, or
/// their cached payload was unreadable).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CachedData {
    pub account: Option<AccountRecord>,
    pub dashboard: Option<Dashboard>,
    pub timetable: Option<Timetable>,
    pub exams: Option<ExamSchedule>,
    pub courses: Option<CoursesPage>,
    pub transcript: Option<Transcript>,
    pub plan: Option<RequiredPlan>,
    pub contact: Option<ContactPage>,
    pub result: Option<GenericPage>,
    pub statuses: Vec<SectionStatusRecord>,
    pub snapshots: Vec<SnapshotMeta>,
    /// Profile photo as a `data:` URL (base64), if cached.
    pub photo_data_url: Option<String>,
    /// Newest snapshot timestamp across all sections.
    pub last_synced_at: Option<i64>,
}

impl CachedData {
    pub fn is_empty(&self) -> bool {
        self.snapshots.is_empty()
    }

    pub fn fetched_at(&self, section: Section) -> Option<i64> {
        self.snapshots
            .iter()
            .find(|s| s.section == section.key())
            .map(|s| s.fetched_at)
    }

    pub fn status_for(&self, section: Section) -> Option<&SectionStatusRecord> {
        self.statuses.iter().find(|s| s.section == section.key())
    }
}

/// Result of the initial startup restore.
#[derive(Debug, Clone)]
pub struct StartupState {
    pub account_id: Option<String>,
    pub cached: Option<CachedData>,
}

/// High-level service. Cheap to clone via `Arc`, safe to share between Tauri
/// commands (sync internals use short-lived locks).
pub struct CitService {
    pub store: Arc<Store>,
    pub secrets: Arc<dyn SecretStore>,
    base_url: String,
    min_interval: Duration,
    sync_options: SyncOptions,
}

impl CitService {
    pub fn new(store: Arc<Store>, secrets: Arc<dyn SecretStore>) -> Self {
        Self::with_options(store, secrets, DEFAULT_BASE_URL, Duration::from_millis(300))
    }

    pub fn with_base_url(
        store: Arc<Store>,
        secrets: Arc<dyn SecretStore>,
        base_url: impl Into<String>,
    ) -> Self {
        Self::with_options(store, secrets, base_url, Duration::from_millis(0))
    }

    pub fn with_options(
        store: Arc<Store>,
        secrets: Arc<dyn SecretStore>,
        base_url: impl Into<String>,
        min_interval: Duration,
    ) -> Self {
        Self {
            store,
            secrets,
            base_url: base_url.into(),
            min_interval,
            sync_options: SyncOptions::default(),
        }
    }

    pub fn with_sync_options(mut self, options: SyncOptions) -> Self {
        self.sync_options = options;
        self
    }

    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    /// Stable, opaque account identifier derived from the student id.
    pub fn account_id_for(student_id: &str) -> String {
        let digest = crate::sync::sha256_hex(format!("cit:{}", student_id.trim()).as_bytes());
        format!("acc_{}", &digest[..16])
    }

    fn build_client(&self) -> Result<CitClient, CoreError> {
        CitClient::with_min_interval(&self.base_url, self.min_interval)
    }

    /// Log in with student id + password, persist secrets, and run a full sync.
    ///
    /// Nothing is persisted when the credentials are rejected.
    pub async fn sign_in(
        &self,
        student_id: &str,
        password: &str,
        progress: Option<ProgressFn<'_>>,
    ) -> Result<SyncReport, CoreError> {
        let sid = student_id.trim();
        if sid.is_empty() || password.is_empty() {
            return Err(CoreError::InvalidCredentials);
        }
        let client = self.build_client()?;
        client.login(sid, password).await?;

        let account_id = Self::account_id_for(sid);
        let now = now_unix();

        // Secrets first (only after the portal accepted the credentials).
        self.secrets
            .set(&password_secret_key(&account_id), password)?;
        if let Some(cookie) = client.session_cookie() {
            self.secrets
                .set(&session_secret_key(&account_id), &cookie)?;
        }

        let existing = self.store.get_account(&account_id)?;
        let account = AccountRecord {
            account_id: account_id.clone(),
            student_id: sid.to_string(),
            display_name: existing
                .as_ref()
                .map(|a| a.display_name.clone())
                .unwrap_or_else(|| sid.to_string()),
            department: existing.as_ref().and_then(|a| a.department.clone()),
            term: existing.as_ref().and_then(|a| a.term.clone()),
            created_at: existing.as_ref().map(|a| a.created_at).unwrap_or(now),
            last_used_at: now,
        };
        self.store.upsert_account(&account)?;
        self.store.set_last_account_id(&account_id)?;

        let creds = Credentials::new(sid, password);
        let report = self
            .run_sync(&client, &account_id, Some(&creds), progress)
            .await;
        self.touch_account(&account_id);
        Ok(report)
    }

    /// Sign in to a previously saved account using its stored password
    /// (one-click login from the saved accounts list on the login screen).
    pub async fn sign_in_saved(
        &self,
        account_id: &str,
        progress: Option<ProgressFn<'_>>,
    ) -> Result<SyncReport, CoreError> {
        let account = self
            .store
            .get_account(account_id)?
            .ok_or_else(|| CoreError::Other("الحساب غير موجود.".to_string()))?;
        let mut password = self
            .secrets
            .get(&password_secret_key(account_id))?
            .ok_or_else(|| {
                CoreError::Other(
                    "لا توجد كلمة مرور محفوظة لهذا الحساب. احذفه من القائمة ثم سجّل الدخول من جديد."
                        .to_string(),
                )
            })?;
        let result = self.sign_in(&account.student_id, &password, progress).await;
        password.zeroize();
        result
    }

    /// Sync the last used account (startup refresh). Returns `Ok(None)` when
    /// no account is remembered.
    pub async fn sync_last(
        &self,
        progress: Option<ProgressFn<'_>>,
    ) -> Result<Option<SyncReport>, CoreError> {
        let Some(account_id) = self.store.last_account_id()? else {
            return Ok(None);
        };
        if self.store.get_account(&account_id)?.is_none() {
            self.store.clear_last_account_id()?;
            return Ok(None);
        }
        let report = self.sync_now(&account_id, progress).await?;
        Ok(Some(report))
    }

    /// Sync a specific account using its stored session (and stored password
    /// for a possible re-login).
    pub async fn sync_now(
        &self,
        account_id: &str,
        progress: Option<ProgressFn<'_>>,
    ) -> Result<SyncReport, CoreError> {
        let account = self
            .store
            .get_account(account_id)?
            .ok_or_else(|| CoreError::Other("الحساب غير موجود.".to_string()))?;

        let client = self.build_client()?;
        if let Some(session) = self.secrets.get(&session_secret_key(account_id))? {
            client.set_session_cookie(Some(session));
        }
        // Re-login needs the portal student id (not the opaque account id) and
        // the stored password, when available.
        let creds = match self.secrets.get(&password_secret_key(account_id))? {
            Some(password) => Some(Credentials::new(account.student_id, password)),
            None => None,
        };

        let report = self
            .run_sync(&client, account_id, creds.as_ref(), progress)
            .await;

        if report.error.as_ref().map(|e| e.code.as_str()) != Some("invalid_credentials") {
            self.touch_account(account_id);
        }
        Ok(report)
    }

    async fn run_sync(
        &self,
        client: &CitClient,
        account_id: &str,
        creds: Option<&Credentials>,
        progress: Option<ProgressFn<'_>>,
    ) -> SyncReport {
        let engine =
            SyncEngine::with_options(&self.store, self.secrets.as_ref(), self.sync_options);
        engine
            .sync_account(client, account_id, creds, progress)
            .await
    }

    fn touch_account(&self, account_id: &str) {
        if let Ok(Some(mut account)) = self.store.get_account(account_id) {
            account.last_used_at = now_unix();
            // Conditional update: a concurrent forget_account must stay final.
            let _ = self.store.update_account_if_exists(&account);
        }
    }

    /// Read everything cached for `account_id`.
    pub fn cached_data(&self, account_id: &str) -> Result<CachedData, CoreError> {
        let mut data = CachedData {
            account: self.store.get_account(account_id)?,
            statuses: self.store.get_section_statuses(account_id)?,
            ..Default::default()
        };

        for snap in self.store.get_all_snapshots(account_id)? {
            data.snapshots.push(SnapshotMeta {
                section: snap.section.clone(),
                fetched_at: snap.fetched_at,
                schema_version: snap.schema_version,
            });
            data.last_synced_at = Some(
                data.last_synced_at
                    .map(|t| t.max(snap.fetched_at))
                    .unwrap_or(snap.fetched_at),
            );
            match Section::from_key(&snap.section) {
                Some(Section::Dashboard) => {
                    data.dashboard = serde_json::from_str(&snap.payload_json).ok();
                }
                Some(Section::Timetable) => {
                    data.timetable = serde_json::from_str(&snap.payload_json).ok();
                }
                Some(Section::Exams) => {
                    data.exams = serde_json::from_str(&snap.payload_json).ok();
                }
                Some(Section::Courses) => {
                    data.courses = serde_json::from_str(&snap.payload_json).ok();
                }
                Some(Section::Transcript) => {
                    data.transcript = serde_json::from_str(&snap.payload_json).ok();
                }
                Some(Section::Plan) => {
                    data.plan = serde_json::from_str(&snap.payload_json).ok();
                }
                Some(Section::Contact) => {
                    data.contact = serde_json::from_str(&snap.payload_json).ok();
                }
                Some(Section::Result) => {
                    data.result = serde_json::from_str(&snap.payload_json).ok();
                }
                None => {}
            }
        }

        if let Some(photo) = self.store.get_photo(account_id)? {
            let b64 = base64::engine::general_purpose::STANDARD.encode(&photo.bytes);
            data.photo_data_url = Some(format!("data:{};base64,{}", photo.content_type, b64));
        }

        Ok(data)
    }

    /// Startup state: remembered account + cached data (no network).
    pub fn startup_state(&self) -> Result<StartupState, CoreError> {
        let account_id = self.store.last_account_id()?;
        match account_id {
            None => Ok(StartupState {
                account_id: None,
                cached: None,
            }),
            Some(id) => {
                if self.store.get_account(&id)?.is_none() {
                    self.store.clear_last_account_id()?;
                    return Ok(StartupState {
                        account_id: None,
                        cached: None,
                    });
                }
                let cached = self.cached_data(&id)?;
                Ok(StartupState {
                    account_id: Some(id),
                    cached: Some(cached),
                })
            }
        }
    }

    /// Best-effort portal logout and local session invalidation. The account,
    /// cached data and saved password stay so the user can sign in again with
    /// one click.
    pub async fn sign_out(&self) -> Result<(), CoreError> {
        if let Some(account_id) = self.store.last_account_id()? {
            let client = self.build_client()?;
            if let Some(session) = self.secrets.get(&session_secret_key(&account_id))? {
                client.set_session_cookie(Some(session));
                client.logout().await;
            }
            self.secrets.delete(&session_secret_key(&account_id))?;
            self.store.clear_last_account_id()?;
        }
        Ok(())
    }

    /// Remove an account and every local trace of it (data + secrets).
    pub fn forget_account(&self, account_id: &str) -> Result<(), CoreError> {
        self.secrets.delete(&password_secret_key(account_id))?;
        self.secrets.delete(&session_secret_key(account_id))?;
        self.store.remove_account(account_id)?;
        if self.store.last_account_id()?.as_deref() == Some(account_id) {
            self.store.clear_last_account_id()?;
        }
        Ok(())
    }

    // ------------------------------------------------------------------ AI keys

    /// Persist an AI provider API key in the OS secret store.
    pub fn save_ai_key(&self, provider_id: &str, api_key: &str) -> Result<(), CoreError> {
        let key = api_key.trim();
        if key.is_empty() {
            self.secrets.delete(&ai_key_secret_key(provider_id))?;
            return Ok(());
        }
        self.secrets.set(&ai_key_secret_key(provider_id), key)
    }

    pub fn delete_ai_key(&self, provider_id: &str) -> Result<(), CoreError> {
        self.secrets.delete(&ai_key_secret_key(provider_id))
    }

    /// Never expose this to the frontend; only used by the AI layer.
    pub fn load_ai_key(&self, provider_id: &str) -> Result<Option<String>, CoreError> {
        self.secrets.get(&ai_key_secret_key(provider_id))
    }
}

/// Format a sync outcome as an Arabic status label (handy for CLI/UI logs).
pub fn outcome_label(outcome: &SectionOutcome) -> &'static str {
    match outcome {
        SectionOutcome::Fresh { changed: true, .. } => "تم التحديث",
        SectionOutcome::Fresh { changed: false, .. } => "محدّث مسبقاً",
        SectionOutcome::Blocked { .. } => "محجوب",
        SectionOutcome::Unavailable { .. } => "غير متاح",
        SectionOutcome::Failed { .. } => "فشل",
    }
}
