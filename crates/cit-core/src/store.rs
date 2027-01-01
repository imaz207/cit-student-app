//! SQLite storage for accounts, per-section snapshots, statuses, photos and
//! settings. Secrets never live here (see [`crate::secrets`]).

use std::path::Path;
use std::sync::{Mutex, MutexGuard};

use rusqlite::{params, Connection, OptionalExtension};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::error::CoreError;
use crate::models::{Announcement, Section};

/// Current schema version stored in SQLite `PRAGMA user_version`.
pub const SCHEMA_VERSION: u32 = 1;

const PRAGMAS: &str = r#"
PRAGMA journal_mode = WAL;
PRAGMA foreign_keys = ON;
PRAGMA synchronous = NORMAL;
PRAGMA busy_timeout = 5000;
"#;

/// Version 1: the original schema (also upgrades unversioned legacy databases
/// created before `PRAGMA user_version` was introduced, preserving all rows).
const INITIAL_SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS meta (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS accounts (
    account_id   TEXT PRIMARY KEY,
    student_id   TEXT NOT NULL,
    display_name TEXT NOT NULL,
    department   TEXT,
    term         TEXT,
    created_at   INTEGER NOT NULL,
    last_used_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS snapshots (
    account_id     TEXT NOT NULL,
    section        TEXT NOT NULL,
    payload_json   TEXT NOT NULL,
    schema_version INTEGER NOT NULL,
    fetched_at     INTEGER NOT NULL,
    content_hash   TEXT NOT NULL,
    PRIMARY KEY (account_id, section)
);

CREATE TABLE IF NOT EXISTS section_status (
    account_id TEXT NOT NULL,
    section    TEXT NOT NULL,
    status     TEXT NOT NULL,
    message    TEXT,
    updated_at INTEGER NOT NULL,
    PRIMARY KEY (account_id, section)
);

CREATE TABLE IF NOT EXISTS photos (
    account_id   TEXT PRIMARY KEY,
    bytes        BLOB NOT NULL,
    content_type TEXT NOT NULL,
    fetched_at   INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS settings (
    key        TEXT PRIMARY KEY,
    value_json TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS announcements (
    id           INTEGER PRIMARY KEY,
    category     TEXT NOT NULL,
    title        TEXT NOT NULL,
    excerpt      TEXT NOT NULL,
    body         TEXT,
    date_text    TEXT NOT NULL DEFAULT '',
    published_at TEXT,
    url          TEXT NOT NULL,
    fetched_at   INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_announcements_fetched
    ON announcements(fetched_at DESC, id DESC);

CREATE TABLE IF NOT EXISTS chat_conversations (
    id         TEXT PRIMARY KEY,
    account_id TEXT NOT NULL,
    title      TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_chat_conversations_account
    ON chat_conversations(account_id, updated_at DESC);

CREATE TABLE IF NOT EXISTS chat_messages (
    id              TEXT PRIMARY KEY,
    conversation_id TEXT NOT NULL REFERENCES chat_conversations(id) ON DELETE CASCADE,
    role            TEXT NOT NULL,
    content         TEXT NOT NULL,
    name            TEXT,
    tool_call_id    TEXT,
    meta_json       TEXT,
    created_at      INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_chat_messages_conversation
    ON chat_messages(conversation_id, created_at);
"#;

/// One ordered, forward-only schema migration.
#[derive(Debug, Clone, Copy)]
struct Migration {
    version: u32,
    sql: &'static str,
}

const MIGRATIONS: &[Migration] = &[Migration {
    version: 1,
    sql: INITIAL_SCHEMA,
}];

fn schema_version_of(conn: &Connection) -> Result<u32, CoreError> {
    let version: i64 = conn.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    u32::try_from(version).map_err(|_| CoreError::storage("رقم إصدار قاعدة البيانات غير صالح"))
}

/// Apply all pending migrations in order, each in its own transaction. Any
/// failure rolls that migration back and leaves `user_version` at the last
/// successfully applied version; the database is never partially migrated.
fn migrate_with(conn: &mut Connection, migrations: &[Migration]) -> Result<(), CoreError> {
    let current = schema_version_of(conn)?;
    for pair in migrations.windows(2) {
        if pair[0].version >= pair[1].version {
            return Err(CoreError::storage("ترتيب ترقيات قاعدة البيانات غير صالح."));
        }
    }
    let latest = migrations.iter().map(|m| m.version).max().unwrap_or(0);
    if current > latest {
        return Err(CoreError::storage(
            "قاعدة البيانات أحدث من إصدار التطبيق الحالي.",
        ));
    }
    let mut applied = current;
    for migration in migrations {
        if migration.version <= applied {
            continue;
        }
        if migration.version != applied + 1 {
            return Err(CoreError::storage(format!(
                "ترقية قاعدة البيانات {} مفقودة.",
                applied + 1
            )));
        }
        let tx = conn.transaction()?;
        tx.execute_batch(migration.sql)?;
        tx.pragma_update(None, "user_version", i64::from(migration.version))?;
        tx.commit()?;
        applied = migration.version;
    }
    Ok(())
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AccountRecord {
    pub account_id: String,
    pub student_id: String,
    pub display_name: String,
    pub department: Option<String>,
    pub term: Option<String>,
    pub created_at: i64,
    pub last_used_at: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SnapshotRecord {
    pub section: String,
    pub payload_json: String,
    pub schema_version: u32,
    pub fetched_at: i64,
    pub content_hash: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SectionStatusRecord {
    pub section: String,
    /// "fresh" | "blocked" | "unavailable" | "failed"
    pub status: String,
    pub message: Option<String>,
    pub updated_at: i64,
}

#[derive(Debug, Clone)]
pub struct PhotoRecord {
    pub bytes: Vec<u8>,
    pub content_type: String,
    pub fetched_at: i64,
}

/// One AI chat conversation, owned by an account.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Conversation {
    pub id: String,
    pub account_id: String,
    pub title: String,
    pub created_at: i64,
    pub updated_at: i64,
}

/// One row of a conversation.
///
/// `role` is one of `"user"`, `"assistant"`, `"tool"`.
/// For `"tool"` rows `name` is the tool name and `meta_json` carries UI data
/// (`{ "args": ..., "ok": bool, "summary": "..." }`). For `"assistant"` rows
/// `meta_json` may carry `{ "model": "...", "fallback": bool }`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ChatMessage {
    pub id: String,
    pub conversation_id: String,
    pub role: String,
    pub content: String,
    pub name: Option<String>,
    pub tool_call_id: Option<String>,
    pub meta_json: Option<String>,
    pub created_at: i64,
}

pub struct Store {
    conn: Mutex<Connection>,
}

impl Store {
    pub fn open(path: &Path) -> Result<Self, CoreError> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent).map_err(CoreError::storage)?;
            }
        }
        let conn = Connection::open(path)?;
        Self::init(conn)
    }

    pub fn open_in_memory() -> Result<Self, CoreError> {
        let conn = Connection::open_in_memory()?;
        Self::init(conn)
    }

    fn init(mut conn: Connection) -> Result<Self, CoreError> {
        conn.execute_batch(PRAGMAS)?;
        migrate_with(&mut conn, MIGRATIONS)?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    fn db(&self) -> MutexGuard<'_, Connection> {
        self.conn.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Schema version currently stored in the database header.
    pub fn schema_version(&self) -> Result<u32, CoreError> {
        schema_version_of(&self.db())
    }

    // ---------------------------------------------------------------- meta

    pub fn meta_get(&self, key: &str) -> Result<Option<String>, CoreError> {
        let db = self.db();
        let value = db
            .query_row(
                "SELECT value FROM meta WHERE key = ?1",
                params![key],
                |row| row.get::<_, String>(0),
            )
            .optional()?;
        Ok(value)
    }

    pub fn meta_set(&self, key: &str, value: &str) -> Result<(), CoreError> {
        self.db().execute(
            "INSERT INTO meta(key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    pub fn meta_delete(&self, key: &str) -> Result<(), CoreError> {
        self.db()
            .execute("DELETE FROM meta WHERE key = ?1", params![key])?;
        Ok(())
    }

    /// Set a meta key only while `account_id` still exists. Returns `false`
    /// (and writes nothing) when the account was deleted concurrently.
    pub fn meta_set_if_account_exists(
        &self,
        account_id: &str,
        key: &str,
        value: &str,
    ) -> Result<bool, CoreError> {
        let changed = self.db().execute(
            r#"INSERT INTO meta(key, value)
               SELECT ?2, ?3
               WHERE EXISTS (SELECT 1 FROM accounts WHERE account_id = ?1)
               ON CONFLICT(key) DO UPDATE SET value = excluded.value"#,
            params![account_id, key, value],
        )?;
        Ok(changed > 0)
    }

    // ------------------------------------------------------------ accounts

    pub fn last_account_id(&self) -> Result<Option<String>, CoreError> {
        self.meta_get("last_account_id")
    }

    pub fn set_last_account_id(&self, account_id: &str) -> Result<(), CoreError> {
        self.meta_set("last_account_id", account_id)
    }

    pub fn clear_last_account_id(&self) -> Result<(), CoreError> {
        self.meta_delete("last_account_id")
    }

    pub fn upsert_account(&self, account: &AccountRecord) -> Result<(), CoreError> {
        self.db().execute(
            r#"INSERT INTO accounts(account_id, student_id, display_name, department, term, created_at, last_used_at)
               VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
               ON CONFLICT(account_id) DO UPDATE SET
                   student_id = excluded.student_id,
                   display_name = excluded.display_name,
                   department = excluded.department,
                   term = excluded.term,
                   last_used_at = excluded.last_used_at"#,
            params![
                account.account_id,
                account.student_id,
                account.display_name,
                account.department,
                account.term,
                account.created_at,
                account.last_used_at
            ],
        )?;
        Ok(())
    }

    /// Update an existing account row without ever recreating a deleted one.
    /// Returns `false` when the account no longer exists.
    pub fn update_account_if_exists(&self, account: &AccountRecord) -> Result<bool, CoreError> {
        let changed = self.db().execute(
            r#"UPDATE accounts
               SET student_id = ?2,
                   display_name = ?3,
                   department = ?4,
                   term = ?5,
                   last_used_at = ?6
               WHERE account_id = ?1"#,
            params![
                account.account_id,
                account.student_id,
                account.display_name,
                account.department,
                account.term,
                account.last_used_at
            ],
        )?;
        Ok(changed > 0)
    }

    pub fn get_account(&self, account_id: &str) -> Result<Option<AccountRecord>, CoreError> {
        let db = self.db();
        let acc = db
            .query_row(
                "SELECT account_id, student_id, display_name, department, term, created_at, last_used_at FROM accounts WHERE account_id = ?1",
                params![account_id],
                |row| {
                    Ok(AccountRecord {
                        account_id: row.get(0)?,
                        student_id: row.get(1)?,
                        display_name: row.get(2)?,
                        department: row.get(3)?,
                        term: row.get(4)?,
                        created_at: row.get(5)?,
                        last_used_at: row.get(6)?,
                    })
                },
            )
            .optional()?;
        Ok(acc)
    }

    pub fn list_accounts(&self) -> Result<Vec<AccountRecord>, CoreError> {
        let db = self.db();
        let mut stmt = db.prepare(
            "SELECT account_id, student_id, display_name, department, term, created_at, last_used_at FROM accounts ORDER BY last_used_at DESC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(AccountRecord {
                account_id: row.get(0)?,
                student_id: row.get(1)?,
                display_name: row.get(2)?,
                department: row.get(3)?,
                term: row.get(4)?,
                created_at: row.get(5)?,
                last_used_at: row.get(6)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    /// Remove the account row and every cached piece of data for it.
    ///
    /// The wipe is a single transaction so a concurrent background sync can
    /// never leave orphaned snapshots/statuses/photos/chat rows behind or
    /// resurrect the account after deletion.
    pub fn remove_account(&self, account_id: &str) -> Result<(), CoreError> {
        let mut db = self.db();
        let tx = db.transaction()?;
        Self::clear_account_data_tx(&tx, account_id)?;
        tx.execute(
            "DELETE FROM accounts WHERE account_id = ?1",
            params![account_id],
        )?;
        tx.execute(
            "DELETE FROM meta WHERE key = 'last_account_id' AND value = ?1",
            params![account_id],
        )?;
        tx.commit()?;
        Ok(())
    }

    // ----------------------------------------------------------- snapshots

    /// Insert or update a snapshot, but only while the account still exists.
    /// A background sync racing with account deletion must not recreate data.
    pub fn save_snapshot(
        &self,
        account_id: &str,
        section: &str,
        payload_json: &str,
        schema_version: u32,
        fetched_at: i64,
        content_hash: &str,
    ) -> Result<(), CoreError> {
        self.db().execute(
            r#"INSERT INTO snapshots(account_id, section, payload_json, schema_version, fetched_at, content_hash)
               SELECT ?1, ?2, ?3, ?4, ?5, ?6
               WHERE EXISTS (SELECT 1 FROM accounts WHERE account_id = ?1)
               ON CONFLICT(account_id, section) DO UPDATE SET
                   payload_json = excluded.payload_json,
                   schema_version = excluded.schema_version,
                   fetched_at = excluded.fetched_at,
                   content_hash = excluded.content_hash"#,
            params![account_id, section, payload_json, schema_version, fetched_at, content_hash],
        )?;
        Ok(())
    }

    pub fn get_snapshot(
        &self,
        account_id: &str,
        section: &str,
    ) -> Result<Option<SnapshotRecord>, CoreError> {
        let db = self.db();
        let rec = db
            .query_row(
                "SELECT section, payload_json, schema_version, fetched_at, content_hash FROM snapshots WHERE account_id = ?1 AND section = ?2",
                params![account_id, section],
                |row| {
                    Ok(SnapshotRecord {
                        section: row.get(0)?,
                        payload_json: row.get(1)?,
                        schema_version: row.get::<_, i64>(2)? as u32,
                        fetched_at: row.get(3)?,
                        content_hash: row.get(4)?,
                    })
                },
            )
            .optional()?;
        Ok(rec)
    }

    /// All cached snapshots for an account, ordered like [`Section::ALL`].
    pub fn get_all_snapshots(&self, account_id: &str) -> Result<Vec<SnapshotRecord>, CoreError> {
        let db = self.db();
        let mut stmt = db.prepare(
            "SELECT section, payload_json, schema_version, fetched_at, content_hash FROM snapshots WHERE account_id = ?1",
        )?;
        let rows = stmt.query_map(params![account_id], |row| {
            Ok(SnapshotRecord {
                section: row.get(0)?,
                payload_json: row.get(1)?,
                schema_version: row.get::<_, i64>(2)? as u32,
                fetched_at: row.get(3)?,
                content_hash: row.get(4)?,
            })
        })?;
        let mut found = Vec::new();
        for r in rows {
            found.push(r?);
        }
        found.sort_by_key(|s| {
            Section::from_key(&s.section)
                .map(|sec| {
                    Section::ALL
                        .iter()
                        .position(|x| *x == sec)
                        .unwrap_or(usize::MAX)
                })
                .unwrap_or(usize::MAX)
        });
        Ok(found)
    }

    /// Typed helper: deserialize a snapshot payload.
    pub fn get_typed_snapshot<T: DeserializeOwned>(
        &self,
        account_id: &str,
        section: &str,
    ) -> Result<Option<T>, CoreError> {
        match self.get_snapshot(account_id, section)? {
            None => Ok(None),
            Some(rec) => match serde_json::from_str::<T>(&rec.payload_json) {
                Ok(v) => Ok(Some(v)),
                Err(_) => Ok(None),
            },
        }
    }

    // ------------------------------------------------------------ statuses

    pub fn set_section_status(
        &self,
        account_id: &str,
        section: &str,
        status: &str,
        message: Option<&str>,
    ) -> Result<(), CoreError> {
        self.db().execute(
            r#"INSERT INTO section_status(account_id, section, status, message, updated_at)
               SELECT ?1, ?2, ?3, ?4, ?5
               WHERE EXISTS (SELECT 1 FROM accounts WHERE account_id = ?1)
               ON CONFLICT(account_id, section) DO UPDATE SET
                   status = excluded.status,
                   message = excluded.message,
                   updated_at = excluded.updated_at"#,
            params![account_id, section, status, message, crate::now_unix()],
        )?;
        Ok(())
    }

    pub fn get_section_statuses(
        &self,
        account_id: &str,
    ) -> Result<Vec<SectionStatusRecord>, CoreError> {
        let db = self.db();
        let mut stmt = db.prepare(
            "SELECT section, status, message, updated_at FROM section_status WHERE account_id = ?1",
        )?;
        let rows = stmt.query_map(params![account_id], |row| {
            Ok(SectionStatusRecord {
                section: row.get(0)?,
                status: row.get(1)?,
                message: row.get(2)?,
                updated_at: row.get(3)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        out.sort_by_key(|s| {
            Section::from_key(&s.section)
                .map(|sec| {
                    Section::ALL
                        .iter()
                        .position(|x| *x == sec)
                        .unwrap_or(usize::MAX)
                })
                .unwrap_or(usize::MAX)
        });
        Ok(out)
    }

    // -------------------------------------------------------------- photos

    pub fn save_photo(
        &self,
        account_id: &str,
        bytes: &[u8],
        content_type: &str,
        fetched_at: i64,
    ) -> Result<(), CoreError> {
        self.db().execute(
            r#"INSERT INTO photos(account_id, bytes, content_type, fetched_at)
               SELECT ?1, ?2, ?3, ?4
               WHERE EXISTS (SELECT 1 FROM accounts WHERE account_id = ?1)
               ON CONFLICT(account_id) DO UPDATE SET
                   bytes = excluded.bytes,
                   content_type = excluded.content_type,
                   fetched_at = excluded.fetched_at"#,
            params![account_id, bytes, content_type, fetched_at],
        )?;
        Ok(())
    }

    /// Save a photo and its source path atomically, only while the account
    /// still exists. Returns `false` when the account was deleted first.
    pub fn save_photo_with_path(
        &self,
        account_id: &str,
        bytes: &[u8],
        content_type: &str,
        fetched_at: i64,
        photo_path: &str,
    ) -> Result<bool, CoreError> {
        let mut db = self.db();
        let tx = db.transaction()?;
        let exists: i64 = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM accounts WHERE account_id = ?1)",
            params![account_id],
            |row| row.get(0),
        )?;
        if exists == 0 {
            return Ok(false);
        }
        tx.execute(
            r#"INSERT INTO photos(account_id, bytes, content_type, fetched_at)
               VALUES (?1, ?2, ?3, ?4)
               ON CONFLICT(account_id) DO UPDATE SET
                   bytes = excluded.bytes,
                   content_type = excluded.content_type,
                   fetched_at = excluded.fetched_at"#,
            params![account_id, bytes, content_type, fetched_at],
        )?;
        tx.execute(
            "INSERT INTO meta(key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![format!("photo_path:{account_id}"), photo_path],
        )?;
        tx.commit()?;
        Ok(true)
    }

    pub fn get_photo(&self, account_id: &str) -> Result<Option<PhotoRecord>, CoreError> {
        let db = self.db();
        let rec = db
            .query_row(
                "SELECT bytes, content_type, fetched_at FROM photos WHERE account_id = ?1",
                params![account_id],
                |row| {
                    Ok(PhotoRecord {
                        bytes: row.get(0)?,
                        content_type: row.get(1)?,
                        fetched_at: row.get(2)?,
                    })
                },
            )
            .optional()?;
        Ok(rec)
    }

    // ------------------------------------------------------------ settings

    pub fn get_setting(&self, key: &str) -> Result<Option<String>, CoreError> {
        let db = self.db();
        let value = db
            .query_row(
                "SELECT value_json FROM settings WHERE key = ?1",
                params![key],
                |row| row.get::<_, String>(0),
            )
            .optional()?;
        Ok(value)
    }

    pub fn set_setting(&self, key: &str, value_json: &str) -> Result<(), CoreError> {
        self.db().execute(
            "INSERT INTO settings(key, value_json) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json",
            params![key, value_json],
        )?;
        Ok(())
    }

    pub fn delete_setting(&self, key: &str) -> Result<(), CoreError> {
        self.db()
            .execute("DELETE FROM settings WHERE key = ?1", params![key])?;
        Ok(())
    }

    pub fn get_setting_json<T: DeserializeOwned>(&self, key: &str) -> Result<Option<T>, CoreError> {
        match self.get_setting(key)? {
            None => Ok(None),
            Some(json) => Ok(serde_json::from_str::<T>(&json).ok()),
        }
    }

    pub fn set_setting_json<T: Serialize>(&self, key: &str, value: &T) -> Result<(), CoreError> {
        let json = serde_json::to_string(value).map_err(|e| CoreError::Other(e.to_string()))?;
        self.set_setting(key, &json)
    }

    // ---------------------------------------------------- announcements

    /// Insert or update public announcements. A missing body never overwrites
    /// a previously fetched full body.
    pub fn upsert_announcements(&self, items: &[Announcement]) -> Result<(), CoreError> {
        if items.is_empty() {
            return Ok(());
        }
        let mut db = self.db();
        let tx = db.transaction()?;
        {
            let mut stmt = tx.prepare(
                r#"INSERT INTO announcements(id, category, title, excerpt, body, date_text, published_at, url, fetched_at)
                   VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
                   ON CONFLICT(id) DO UPDATE SET
                       category = excluded.category,
                       title = excluded.title,
                       excerpt = excluded.excerpt,
                       body = COALESCE(excluded.body, announcements.body),
                       date_text = CASE WHEN excluded.date_text <> '' THEN excluded.date_text ELSE announcements.date_text END,
                       published_at = COALESCE(excluded.published_at, announcements.published_at),
                       url = excluded.url,
                       fetched_at = excluded.fetched_at"#,
            )?;
            for a in items {
                stmt.execute(params![
                    a.id,
                    a.category,
                    a.title,
                    a.excerpt,
                    a.body,
                    a.date_text,
                    a.published_at,
                    a.url,
                    a.fetched_at
                ])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    /// All cached announcements, newest first (bounded to 60 rows).
    pub fn list_announcements(&self) -> Result<Vec<Announcement>, CoreError> {
        let db = self.db();
        let mut stmt = db.prepare(
            "SELECT id, category, title, excerpt, body, date_text, published_at, url, fetched_at
             FROM announcements ORDER BY id DESC LIMIT 60",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(Announcement {
                id: row.get(0)?,
                category: row.get(1)?,
                title: row.get(2)?,
                excerpt: row.get(3)?,
                body: row.get(4)?,
                date_text: row.get(5)?,
                published_at: row.get(6)?,
                url: row.get(7)?,
                fetched_at: row.get(8)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    /// `(id, body)` pairs already stored, used to avoid refetching detail pages.
    pub fn announcement_bodies(&self) -> Result<Vec<(i64, Option<String>)>, CoreError> {
        let db = self.db();
        let mut stmt = db.prepare("SELECT id, body FROM announcements")?;
        let rows = stmt.query_map([], |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, Option<String>>(1)?))
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    /// Keep only the newest `keep` announcements.
    pub fn prune_announcements(&self, keep: usize) -> Result<(), CoreError> {
        self.db().execute(
            "DELETE FROM announcements WHERE id NOT IN (SELECT id FROM announcements ORDER BY id DESC LIMIT ?1)",
            params![keep as i64],
        )?;
        Ok(())
    }

    // ------------------------------------------------------- chat storage

    /// Create a new conversation and return it.
    pub fn create_conversation(
        &self,
        account_id: &str,
        title: &str,
    ) -> Result<Conversation, CoreError> {
        let now = crate::now_unix();
        let id = uuid::Uuid::new_v4().to_string();
        let title = title.trim();
        let title = if title.is_empty() {
            "محادثة جديدة"
        } else {
            title
        };
        self.db().execute(
            "INSERT INTO chat_conversations(id, account_id, title, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?4)",
            params![id, account_id, title, now],
        )?;
        Ok(Conversation {
            id,
            account_id: account_id.to_string(),
            title: title.to_string(),
            created_at: now,
            updated_at: now,
        })
    }

    /// Create a conversation only while the owning account still exists.
    /// This keeps an in-flight assistant turn from resurrecting chat rows after
    /// the account was forgotten.
    pub fn create_conversation_for_existing_account(
        &self,
        account_id: &str,
        title: &str,
    ) -> Result<Option<Conversation>, CoreError> {
        let now = crate::now_unix();
        let id = uuid::Uuid::new_v4().to_string();
        let title = title.trim();
        let title = if title.is_empty() {
            "محادثة جديدة"
        } else {
            title
        };
        let inserted = self.db().execute(
            "INSERT INTO chat_conversations(id, account_id, title, created_at, updated_at) \
             SELECT ?1, ?2, ?3, ?4, ?4 \
             WHERE EXISTS (SELECT 1 FROM accounts WHERE account_id = ?2)",
            params![id, account_id, title, now],
        )?;
        if inserted == 0 {
            return Ok(None);
        }
        Ok(Some(Conversation {
            id,
            account_id: account_id.to_string(),
            title: title.to_string(),
            created_at: now,
            updated_at: now,
        }))
    }

    pub fn list_conversations(&self, account_id: &str) -> Result<Vec<Conversation>, CoreError> {
        let db = self.db();
        let mut stmt = db.prepare(
            "SELECT id, account_id, title, created_at, updated_at FROM chat_conversations WHERE account_id = ?1 ORDER BY updated_at DESC, created_at DESC, rowid DESC",
        )?;
        let rows = stmt.query_map(params![account_id], map_conversation)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn get_conversation(
        &self,
        conversation_id: &str,
    ) -> Result<Option<Conversation>, CoreError> {
        let db = self.db();
        let conv = db
            .query_row(
                "SELECT id, account_id, title, created_at, updated_at FROM chat_conversations WHERE id = ?1",
                params![conversation_id],
                map_conversation,
            )
            .optional()?;
        Ok(conv)
    }

    pub fn rename_conversation(&self, conversation_id: &str, title: &str) -> Result<(), CoreError> {
        let title = title.trim();
        if title.is_empty() {
            return Ok(());
        }
        self.db().execute(
            "UPDATE chat_conversations SET title = ?2, updated_at = ?3 WHERE id = ?1",
            params![conversation_id, title, crate::now_unix()],
        )?;
        Ok(())
    }

    pub fn touch_conversation(&self, conversation_id: &str) -> Result<(), CoreError> {
        self.db().execute(
            "UPDATE chat_conversations SET updated_at = ?2 WHERE id = ?1",
            params![conversation_id, crate::now_unix()],
        )?;
        Ok(())
    }

    pub fn delete_conversation(&self, conversation_id: &str) -> Result<(), CoreError> {
        let db = self.db();
        db.execute(
            "DELETE FROM chat_messages WHERE conversation_id = ?1",
            params![conversation_id],
        )?;
        db.execute(
            "DELETE FROM chat_conversations WHERE id = ?1",
            params![conversation_id],
        )?;
        Ok(())
    }

    /// Append a message to a conversation and bump its `updated_at`.
    #[allow(clippy::too_many_arguments)]
    pub fn add_chat_message(
        &self,
        conversation_id: &str,
        role: &str,
        content: &str,
        name: Option<&str>,
        tool_call_id: Option<&str>,
        meta_json: Option<&str>,
    ) -> Result<ChatMessage, CoreError> {
        let now = crate::now_unix();
        let id = uuid::Uuid::new_v4().to_string();
        let db = self.db();
        db.execute(
            r#"INSERT INTO chat_messages(id, conversation_id, role, content, name, tool_call_id, meta_json, created_at)
               VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)"#,
            params![id, conversation_id, role, content, name, tool_call_id, meta_json, now],
        )?;
        db.execute(
            "UPDATE chat_conversations SET updated_at = ?2 WHERE id = ?1",
            params![conversation_id, now],
        )?;
        Ok(ChatMessage {
            id,
            conversation_id: conversation_id.to_string(),
            role: role.to_string(),
            content: content.to_string(),
            name: name.map(str::to_string),
            tool_call_id: tool_call_id.map(str::to_string),
            meta_json: meta_json.map(str::to_string),
            created_at: now,
        })
    }

    pub fn list_chat_messages(&self, conversation_id: &str) -> Result<Vec<ChatMessage>, CoreError> {
        let db = self.db();
        let mut stmt = db.prepare(
            "SELECT id, conversation_id, role, content, name, tool_call_id, meta_json, created_at FROM chat_messages WHERE conversation_id = ?1 ORDER BY created_at ASC, rowid ASC",
        )?;
        let rows = stmt.query_map(params![conversation_id], |row| {
            Ok(ChatMessage {
                id: row.get(0)?,
                conversation_id: row.get(1)?,
                role: row.get(2)?,
                content: row.get(3)?,
                name: row.get(4)?,
                tool_call_id: row.get(5)?,
                meta_json: row.get(6)?,
                created_at: row.get(7)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    // --------------------------------------------------------------- wipe

    fn clear_account_data_tx(
        tx: &rusqlite::Transaction<'_>,
        account_id: &str,
    ) -> Result<(), CoreError> {
        tx.execute(
            "DELETE FROM snapshots WHERE account_id = ?1",
            params![account_id],
        )?;
        tx.execute(
            "DELETE FROM section_status WHERE account_id = ?1",
            params![account_id],
        )?;
        tx.execute(
            "DELETE FROM photos WHERE account_id = ?1",
            params![account_id],
        )?;
        tx.execute(
            "DELETE FROM chat_messages WHERE conversation_id IN (SELECT id FROM chat_conversations WHERE account_id = ?1)",
            params![account_id],
        )?;
        tx.execute(
            "DELETE FROM chat_conversations WHERE account_id = ?1",
            params![account_id],
        )?;
        tx.execute(
            "DELETE FROM meta WHERE key = ?1",
            params![format!("photo_path:{account_id}")],
        )?;
        Ok(())
    }

    /// Delete cached portal data and chat history for an account but keep the
    /// account row and global settings.
    pub fn clear_account_data(&self, account_id: &str) -> Result<(), CoreError> {
        let mut db = self.db();
        let tx = db.transaction()?;
        Self::clear_account_data_tx(&tx, account_id)?;
        tx.commit()?;
        Ok(())
    }

    /// Delete every cached portal datum and chat for all accounts (keeps
    /// global settings).
    pub fn clear_all_account_data(&self) -> Result<(), CoreError> {
        let mut db = self.db();
        let tx = db.transaction()?;
        tx.execute("DELETE FROM chat_messages", [])?;
        tx.execute("DELETE FROM chat_conversations", [])?;
        tx.execute("DELETE FROM snapshots", [])?;
        tx.execute("DELETE FROM section_status", [])?;
        tx.execute("DELETE FROM photos", [])?;
        tx.execute("DELETE FROM accounts", [])?;
        tx.execute(
            "DELETE FROM meta WHERE key = 'last_account_id' OR key LIKE 'photo_path:%'",
            [],
        )?;
        tx.commit()?;
        Ok(())
    }
}

fn map_conversation(row: &rusqlite::Row<'_>) -> rusqlite::Result<Conversation> {
    Ok(Conversation {
        id: row.get(0)?,
        account_id: row.get(1)?,
        title: row.get(2)?,
        created_at: row.get(3)?,
        updated_at: row.get(4)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn temp_db() -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("cit.db");
        (dir, path)
    }

    #[test]
    fn fresh_database_migrates_to_latest_version() {
        assert_eq!(
            MIGRATIONS.last().map(|m| m.version),
            Some(SCHEMA_VERSION),
            "SCHEMA_VERSION must match the latest migration"
        );
        let store = Store::open_in_memory().unwrap();
        assert_eq!(store.schema_version().unwrap(), SCHEMA_VERSION);
        store.meta_set("k", "v").unwrap();
        assert_eq!(store.meta_get("k").unwrap().as_deref(), Some("v"));
    }

    #[test]
    fn existing_unversioned_database_is_upgraded_without_data_loss() {
        let (_dir, path) = temp_db();
        {
            let conn = Connection::open(&path).unwrap();
            conn.execute_batch(INITIAL_SCHEMA).unwrap();
            assert_eq!(schema_version_of(&conn).unwrap(), 0);
            conn.execute("INSERT INTO meta(key, value) VALUES ('old', 'kept')", [])
                .unwrap();
            conn.execute(
                "INSERT INTO accounts(account_id, student_id, display_name, created_at, last_used_at)
                 VALUES ('acc_legacy', '1', 'Legacy', 10, 20)",
                [],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO snapshots(account_id, section, payload_json, schema_version, fetched_at, content_hash)
                 VALUES ('acc_legacy', 'dashboard', '{\"old\":true}', 1, 20, 'hash')",
                [],
            )
            .unwrap();
        }
        let store = Store::open(&path).unwrap();
        assert_eq!(store.schema_version().unwrap(), SCHEMA_VERSION);
        assert_eq!(store.meta_get("old").unwrap().as_deref(), Some("kept"));
        let account = store.get_account("acc_legacy").unwrap().unwrap();
        assert_eq!(account.display_name, "Legacy");
        let snap = store
            .get_snapshot("acc_legacy", "dashboard")
            .unwrap()
            .unwrap();
        assert_eq!(snap.payload_json, "{\"old\":true}");
        // Re-opening is idempotent.
        drop(store);
        let reopened = Store::open(&path).unwrap();
        assert_eq!(reopened.schema_version().unwrap(), SCHEMA_VERSION);
        assert_eq!(reopened.meta_get("old").unwrap().as_deref(), Some("kept"));
    }

    #[test]
    fn ordered_migrations_apply_only_new_versions_and_preserve_data() {
        let (_dir, path) = temp_db();
        let mut conn = Connection::open(&path).unwrap();
        conn.execute_batch(INITIAL_SCHEMA).unwrap();
        conn.pragma_update(None, "user_version", 1i64).unwrap();
        conn.execute("INSERT INTO meta(key, value) VALUES ('keep', 'yes')", [])
            .unwrap();

        let migrations = [
            Migration {
                version: 1,
                sql: "CREATE TABLE should_not_run(x INTEGER);",
            },
            Migration {
                version: 2,
                sql:
                    "CREATE TABLE v2_table(value TEXT); INSERT INTO v2_table(value) VALUES ('ok');",
            },
        ];
        migrate_with(&mut conn, &migrations).unwrap();
        assert_eq!(schema_version_of(&conn).unwrap(), 2);
        let kept: String = conn
            .query_row("SELECT value FROM meta WHERE key = 'keep'", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(kept, "yes");
        let v2: String = conn
            .query_row("SELECT value FROM v2_table", [], |r| r.get(0))
            .unwrap();
        assert_eq!(v2, "ok");
        // Calling again is a no-op.
        migrate_with(&mut conn, &migrations).unwrap();
        assert_eq!(schema_version_of(&conn).unwrap(), 2);
    }

    #[test]
    fn failed_migration_rolls_back_and_keeps_previous_version() {
        let (_dir, path) = temp_db();
        let mut conn = Connection::open(&path).unwrap();
        conn.execute_batch(INITIAL_SCHEMA).unwrap();
        conn.pragma_update(None, "user_version", 1i64).unwrap();
        conn.execute("INSERT INTO meta(key, value) VALUES ('safe', '1')", [])
            .unwrap();

        let bad = [
            Migration {
                version: 1,
                sql: INITIAL_SCHEMA,
            },
            Migration {
                version: 2,
                sql: "CREATE TABLE partial_v2(x INTEGER); INSERT INTO missing_table VALUES (1);",
            },
        ];
        assert!(migrate_with(&mut conn, &bad).is_err());
        assert_eq!(schema_version_of(&conn).unwrap(), 1);
        let partial_exists: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'partial_v2'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(partial_exists, 0, "failed migration must roll back fully");
        let safe: String = conn
            .query_row("SELECT value FROM meta WHERE key = 'safe'", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(safe, "1");

        // A failed first migration on a fresh DB leaves version 0 and no tables.
        let mut fresh = Connection::open_in_memory().unwrap();
        let bad_first = [Migration {
            version: 1,
            sql: "CREATE TABLE partial_v1(x INTEGER); INSERT INTO missing_table VALUES (1);",
        }];
        assert!(migrate_with(&mut fresh, &bad_first).is_err());
        assert_eq!(schema_version_of(&fresh).unwrap(), 0);
        let partial_exists: i64 = fresh
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'partial_v1'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(partial_exists, 0);

        // The database is usable after the failure once a valid migration runs.
        let good = [Migration {
            version: 1,
            sql: INITIAL_SCHEMA,
        }];
        migrate_with(&mut fresh, &good).unwrap();
        assert_eq!(schema_version_of(&fresh).unwrap(), 1);
    }

    #[test]
    fn newer_database_schema_is_rejected() {
        let mut conn = Connection::open_in_memory().unwrap();
        migrate_with(&mut conn, MIGRATIONS).unwrap();
        conn.pragma_update(None, "user_version", 999i64).unwrap();
        let err = migrate_with(&mut conn, MIGRATIONS).unwrap_err();
        assert_eq!(err.code(), "storage");
    }
}
