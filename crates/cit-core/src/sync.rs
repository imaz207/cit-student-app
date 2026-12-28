//! Sync engine: fetches every portal section, updates the local cache and
//! records per-section status.
//!
//! Design goals:
//! - A failure in one section never throws away good cached data.
//! - If the session expires mid-sync the engine re-authenticates once (when
//!   credentials are available) and retries the failed request.
//! - A network failure is fatal and stops the sync early (offline fallback).
//! - Every successful section is hashed so the UI can be told whether the
//!   data actually changed.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::client::{CitClient, ResultProbe};
use crate::error::CoreError;
use crate::models::*;
use crate::now_unix;
use crate::secrets::{session_secret_key, Credentials, SecretStore};
use crate::store::{AccountRecord, Store};

const BLOCKED_RESULT_MESSAGE: &str = "النتيجة غير متاحة بعد — بانتظار تعبئة نموذج التقييم.";

/// Options controlling a sync run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SyncOptions {
    /// Fetch and cache the student's profile photo. Default: true.
    pub fetch_photo: bool,
}

impl Default for SyncOptions {
    fn default() -> Self {
        Self { fetch_photo: true }
    }
}

/// Outcome of a single section.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "kind"
)]
pub enum SectionOutcome {
    /// Data fetched and cached. `changed` is false when the payload hash is
    /// identical to the previous snapshot.
    Fresh { changed: bool, fetched_at: i64 },
    /// The portal intentionally blocks the page until a condition is met
    /// (e.g. the evaluation form). Not an error.
    Blocked { message: String },
    /// The page is currently unavailable on the portal. Not an error.
    Unavailable { message: String },
    /// The request or parsing failed. Previous cached data (if any) is kept.
    Failed { code: String, message: String },
}

impl SectionOutcome {
    pub fn is_failure(&self) -> bool {
        matches!(self, SectionOutcome::Failed { .. })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SectionResult {
    pub section: String,
    pub outcome: SectionOutcome,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ErrorInfo {
    pub code: String,
    pub message: String,
}

impl From<&CoreError> for ErrorInfo {
    fn from(err: &CoreError) -> Self {
        Self {
            code: err.code().to_string(),
            message: err.to_string(),
        }
    }
}

/// Summary of one sync run.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SyncReport {
    pub account_id: String,
    pub started_at: i64,
    pub finished_at: i64,
    pub results: Vec<SectionResult>,
    /// True when the engine had to log in again during this sync.
    pub reauthenticated: bool,
    /// Set for fatal errors (network down, invalid credentials, session
    /// expired without credentials). Sections not present in `results` were
    /// not attempted.
    pub error: Option<ErrorInfo>,
}

impl SyncReport {
    pub fn result_for(&self, section: Section) -> Option<&SectionResult> {
        self.results.iter().find(|r| r.section == section.key())
    }

    pub fn all_fresh(&self) -> bool {
        self.error.is_none()
            && self
                .results
                .iter()
                .all(|r| matches!(r.outcome, SectionOutcome::Fresh { .. }))
    }
}

/// Progress events emitted while syncing (for the UI and the CLI).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "type"
)]
pub enum SyncEvent {
    SectionStarted {
        section: String,
    },
    SectionFinished {
        section: String,
        outcome: SectionOutcome,
    },
    Reauthenticated,
    Finished {
        report: SyncReport,
    },
}

pub type ProgressFn<'a> = &'a (dyn Fn(SyncEvent) + Send + Sync);

pub fn sha256_hex(data: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(data);
    hex::encode(hasher.finalize())
}

#[allow(dead_code)]
enum Fetched {
    Json(String),
    Blocked(String),
    Unavailable(String),
}

/// Performs section-by-section sync. Cheap to construct per run.
pub struct SyncEngine<'a> {
    store: &'a Store,
    secrets: &'a dyn SecretStore,
    options: SyncOptions,
}

impl<'a> SyncEngine<'a> {
    pub fn new(store: &'a Store, secrets: &'a dyn SecretStore) -> Self {
        Self {
            store,
            secrets,
            options: SyncOptions::default(),
        }
    }

    pub fn with_options(
        store: &'a Store,
        secrets: &'a dyn SecretStore,
        options: SyncOptions,
    ) -> Self {
        Self {
            store,
            secrets,
            options,
        }
    }

    /// Sync all sections for `account_id` using an already-constructed client
    /// (which may or may not hold a session cookie).
    pub async fn sync_account(
        &self,
        client: &CitClient,
        account_id: &str,
        creds: Option<&Credentials>,
        progress: Option<ProgressFn<'_>>,
    ) -> SyncReport {
        let emit = |ev: SyncEvent| {
            if let Some(p) = progress {
                p(ev);
            }
        };

        let started_at = now_unix();
        let mut results: Vec<SectionResult> = Vec::new();
        let mut error: Option<ErrorInfo> = None;
        let mut reauthenticated = false;

        'sections: for section in Section::ALL {
            let section_key = section.key().to_string();
            emit(SyncEvent::SectionStarted {
                section: section_key.clone(),
            });

            let mut relogin_attempted = false;

            loop {
                match self.fetch_section(client, section).await {
                    Ok(Fetched::Json(payload)) => {
                        let fetched_at = now_unix();
                        let hash = sha256_hex(payload.as_bytes());
                        let prev_hash = self
                            .store
                            .get_snapshot(account_id, section.key())
                            .ok()
                            .flatten()
                            .map(|s| s.content_hash);
                        let changed = prev_hash.as_deref() != Some(hash.as_str());
                        if let Err(e) = self.store.save_snapshot(
                            account_id,
                            section.key(),
                            &payload,
                            section.schema_version(),
                            fetched_at,
                            &hash,
                        ) {
                            tracing::warn!(section = section.key(), error = %e, "failed to save snapshot");
                        }
                        let _ =
                            self.store
                                .set_section_status(account_id, section.key(), "fresh", None);

                        if section == Section::Dashboard {
                            self.after_dashboard(client, account_id, &payload).await;
                        }

                        let outcome = SectionOutcome::Fresh {
                            changed,
                            fetched_at,
                        };
                        emit(SyncEvent::SectionFinished {
                            section: section_key.clone(),
                            outcome: outcome.clone(),
                        });
                        results.push(SectionResult {
                            section: section_key,
                            outcome,
                        });
                        break;
                    }
                    Ok(Fetched::Blocked(message)) => {
                        let _ = self.store.set_section_status(
                            account_id,
                            section.key(),
                            "blocked",
                            Some(&message),
                        );
                        let outcome = SectionOutcome::Blocked { message };
                        emit(SyncEvent::SectionFinished {
                            section: section_key.clone(),
                            outcome: outcome.clone(),
                        });
                        results.push(SectionResult {
                            section: section_key,
                            outcome,
                        });
                        break;
                    }
                    Ok(Fetched::Unavailable(message)) => {
                        let _ = self.store.set_section_status(
                            account_id,
                            section.key(),
                            "unavailable",
                            Some(&message),
                        );
                        let outcome = SectionOutcome::Unavailable { message };
                        emit(SyncEvent::SectionFinished {
                            section: section_key.clone(),
                            outcome: outcome.clone(),
                        });
                        results.push(SectionResult {
                            section: section_key,
                            outcome,
                        });
                        break;
                    }
                    Err(CoreError::SessionExpired) => {
                        if !relogin_attempted && !reauthenticated {
                            if let Some(c) = creds {
                                relogin_attempted = true;
                                match client.login(&c.student_id, &c.password).await {
                                    Ok(()) => {
                                        reauthenticated = true;
                                        if let Some(sid) = client.session_cookie() {
                                            let _ = self
                                                .secrets
                                                .set(&session_secret_key(account_id), &sid);
                                        }
                                        emit(SyncEvent::Reauthenticated);
                                        continue;
                                    }
                                    Err(e) => {
                                        let info = ErrorInfo::from(&e);
                                        let _ = self.store.set_section_status(
                                            account_id,
                                            section.key(),
                                            "failed",
                                            Some(&info.message),
                                        );
                                        results.push(SectionResult {
                                            section: section_key,
                                            outcome: SectionOutcome::Failed {
                                                code: info.code.clone(),
                                                message: info.message.clone(),
                                            },
                                        });
                                        error = Some(info);
                                        break 'sections;
                                    }
                                }
                            }
                        }
                        let err = CoreError::SessionExpired;
                        let info = ErrorInfo::from(&err);
                        let _ = self.store.set_section_status(
                            account_id,
                            section.key(),
                            "failed",
                            Some(&info.message),
                        );
                        results.push(SectionResult {
                            section: section_key,
                            outcome: SectionOutcome::Failed {
                                code: info.code.clone(),
                                message: info.message.clone(),
                            },
                        });
                        error = Some(info);
                        break 'sections;
                    }
                    Err(CoreError::Network(_)) => {
                        let info = ErrorInfo::from(&CoreError::Network(String::new()));
                        let _ = self.store.set_section_status(
                            account_id,
                            section.key(),
                            "failed",
                            Some(&info.message),
                        );
                        results.push(SectionResult {
                            section: section_key,
                            outcome: SectionOutcome::Failed {
                                code: info.code.clone(),
                                message: info.message.clone(),
                            },
                        });
                        error = Some(info);
                        break 'sections;
                    }
                    Err(e) => {
                        let info = ErrorInfo::from(&e);
                        let _ = self.store.set_section_status(
                            account_id,
                            section.key(),
                            "failed",
                            Some(&info.message),
                        );
                        results.push(SectionResult {
                            section: section_key,
                            outcome: SectionOutcome::Failed {
                                code: info.code.clone(),
                                message: info.message.clone(),
                            },
                        });
                        break;
                    }
                }
            }
        }

        let finished_at = now_unix();
        let report = SyncReport {
            account_id: account_id.to_string(),
            started_at,
            finished_at,
            results,
            reauthenticated,
            error,
        };
        emit(SyncEvent::Finished {
            report: report.clone(),
        });
        report
    }

    async fn fetch_section(
        &self,
        client: &CitClient,
        section: Section,
    ) -> Result<Fetched, CoreError> {
        match section {
            Section::Dashboard => {
                let page = client.fetch_dashboard().await?;
                Ok(Fetched::Json(to_json(&page)?))
            }
            Section::Timetable => {
                let page = client.fetch_timetable().await?;
                Ok(Fetched::Json(to_json(&page)?))
            }
            Section::Exams => {
                let page = client.fetch_exams().await?;
                Ok(Fetched::Json(to_json(&page)?))
            }
            Section::Courses => {
                let page = client.fetch_courses().await?;
                Ok(Fetched::Json(to_json(&page)?))
            }
            Section::Transcript => {
                let page = client.fetch_transcript().await?;
                Ok(Fetched::Json(to_json(&page)?))
            }
            Section::Plan => {
                let page = client.fetch_plan().await?;
                Ok(Fetched::Json(to_json(&page)?))
            }
            Section::Contact => {
                let page = client.fetch_contact().await?;
                Ok(Fetched::Json(to_json(&page)?))
            }
            Section::Result => match client.fetch_result().await? {
                ResultProbe::Blocked => Ok(Fetched::Blocked(BLOCKED_RESULT_MESSAGE.to_string())),
                ResultProbe::Available(page) => Ok(Fetched::Json(to_json(&page)?)),
            },
        }
    }

    /// Update the account row from dashboard data and cache the photo.
    async fn after_dashboard(&self, client: &CitClient, account_id: &str, payload: &str) {
        let Ok(dashboard) = serde_json::from_str::<Dashboard>(payload) else {
            return;
        };
        let now = now_unix();
        let existing = self.store.get_account(account_id).ok().flatten();
        let account = AccountRecord {
            account_id: account_id.to_string(),
            student_id: if dashboard.profile.student_id.is_empty() {
                existing
                    .as_ref()
                    .map(|a| a.student_id.clone())
                    .unwrap_or_default()
            } else {
                dashboard.profile.student_id.clone()
            },
            display_name: if dashboard.profile.full_name.is_empty() {
                existing
                    .as_ref()
                    .map(|a| a.display_name.clone())
                    .unwrap_or_default()
            } else {
                dashboard.profile.full_name.clone()
            },
            department: non_empty(&dashboard.profile.department)
                .or_else(|| existing.as_ref().and_then(|a| a.department.clone())),
            term: non_empty(&dashboard.profile.term)
                .or_else(|| existing.as_ref().and_then(|a| a.term.clone())),
            created_at: existing.as_ref().map(|a| a.created_at).unwrap_or(now),
            last_used_at: now,
        };
        if let Err(e) = self.store.upsert_account(&account) {
            tracing::warn!(error = %e, "failed to update account from dashboard");
        }

        if !self.options.fetch_photo {
            return;
        }
        if let Some(rel) = dashboard.profile.photo_path.as_deref() {
            match client.fetch_photo(rel).await {
                Ok(photo) => {
                    if let Err(e) =
                        self.store
                            .save_photo(account_id, &photo.bytes, &photo.content_type, now)
                    {
                        tracing::warn!(error = %e, "failed to save photo");
                    } else {
                        let _ = self
                            .store
                            .meta_set(&format!("photo_path:{account_id}"), rel);
                    }
                }
                Err(e) => {
                    // A missing photo is not a sync failure.
                    tracing::debug!(error = %e, "photo fetch skipped");
                }
            }
        }
    }
}

fn to_json<T: Serialize>(value: &T) -> Result<String, CoreError> {
    serde_json::to_string(value).map_err(|e| CoreError::Other(e.to_string()))
}

fn non_empty(s: &str) -> Option<String> {
    let t = s.trim();
    if t.is_empty() {
        None
    } else {
        Some(t.to_string())
    }
}
