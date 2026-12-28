//! Verifies the real Windows Credential Manager round-trip with a throwaway key.
//! Skipped automatically on non-Windows targets.

#![cfg(windows)]

use cit_core::secrets::{SecretStore, WindowsSecretStore};

#[test]
fn windows_credential_manager_round_trip() {
    let store = WindowsSecretStore;
    let key = format!("selftest:{}", uuid_like());
    // Make sure we start clean.
    let _ = store.delete(&key);

    assert_eq!(store.get(&key).unwrap(), None);
    store.set(&key, "secret-value-123").unwrap();
    assert_eq!(
        store.get(&key).unwrap().as_deref(),
        Some("secret-value-123")
    );
    store.set(&key, "rotated-value").unwrap();
    assert_eq!(store.get(&key).unwrap().as_deref(), Some("rotated-value"));
    store.delete(&key).unwrap();
    assert_eq!(store.get(&key).unwrap(), None);
    // Deleting a missing entry is not an error.
    store.delete(&key).unwrap();
}

fn uuid_like() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    format!("{nanos:x}")
}
