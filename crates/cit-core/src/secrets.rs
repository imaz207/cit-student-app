//! Secret storage abstraction.
//!
//! On Windows production uses the Windows Credential Manager (via `keyring`).
//! On Android the app provides an Android Keystore backed implementation.
//! Tests use [`MemorySecretStore`]. Secrets (passwords, session ids, AI API
//! keys) are never written to SQLite, settings, logs or the frontend.

use std::collections::HashMap;
use std::sync::Mutex;

use zeroize::{Zeroize, ZeroizeOnDrop};

use crate::error::CoreError;

pub const SERVICE_NAME: &str = "cit-student-app";

/// In-memory credentials used while signing in or re-authenticating.
/// Wiped from memory on drop.
#[derive(Zeroize, ZeroizeOnDrop)]
pub struct Credentials {
    pub student_id: String,
    pub password: String,
}

impl Credentials {
    pub fn new(student_id: impl Into<String>, password: impl Into<String>) -> Self {
        Self {
            student_id: student_id.into(),
            password: password.into(),
        }
    }
}

impl std::fmt::Debug for Credentials {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Credentials")
            .field("student_id", &self.student_id)
            .field("password", &"***")
            .finish()
    }
}

pub fn session_secret_key(account_id: &str) -> String {
    format!("erp-session:{account_id}")
}

pub fn password_secret_key(account_id: &str) -> String {
    format!("erp-password:{account_id}")
}

pub fn ai_key_secret_key(provider_id: &str) -> String {
    format!("ai-api-key:{provider_id}")
}

pub trait SecretStore: Send + Sync {
    fn get(&self, key: &str) -> Result<Option<String>, CoreError>;
    fn set(&self, key: &str, value: &str) -> Result<(), CoreError>;
    fn delete(&self, key: &str) -> Result<(), CoreError>;
}

/// Windows Credential Manager backed store (per Windows user).
#[cfg(windows)]
pub struct WindowsSecretStore;

#[cfg(windows)]
impl SecretStore for WindowsSecretStore {
    fn get(&self, key: &str) -> Result<Option<String>, CoreError> {
        let entry = keyring::Entry::new(SERVICE_NAME, key).map_err(CoreError::secret)?;
        match entry.get_password() {
            Ok(value) => Ok(Some(value)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(CoreError::secret(e)),
        }
    }

    fn set(&self, key: &str, value: &str) -> Result<(), CoreError> {
        let entry = keyring::Entry::new(SERVICE_NAME, key).map_err(CoreError::secret)?;
        entry.set_password(value).map_err(CoreError::secret)
    }

    fn delete(&self, key: &str) -> Result<(), CoreError> {
        let entry = keyring::Entry::new(SERVICE_NAME, key).map_err(CoreError::secret)?;
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(CoreError::secret(e)),
        }
    }
}

/// In-memory store for tests and the developer CLI.
#[derive(Default)]
pub struct MemorySecretStore {
    map: Mutex<HashMap<String, String>>,
}

impl MemorySecretStore {
    pub fn new() -> Self {
        Self::default()
    }
}

impl SecretStore for MemorySecretStore {
    fn get(&self, key: &str) -> Result<Option<String>, CoreError> {
        Ok(self
            .map
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(key)
            .cloned())
    }

    fn set(&self, key: &str, value: &str) -> Result<(), CoreError> {
        self.map
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(key.to_string(), value.to_string());
        Ok(())
    }

    fn delete(&self, key: &str) -> Result<(), CoreError> {
        self.map
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(key);
        Ok(())
    }
}
