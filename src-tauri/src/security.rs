//! Optional screen-lock PIN.
//!
//! The PIN itself is never stored: only an Argon2id hash (PHC string with a
//! random salt from the OS RNG) lives in the OS secret store (Windows
//! Credential Manager) under the `pin-hash` key. The frontend only learns
//! whether a PIN is configured and whether the app is locked.
//!
//! This is a screen lock for the app, not disk encryption and not a
//! replacement for the Windows account password.

use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::{Algorithm, Argon2, Params, Version};
use serde::Serialize;

use cit_core::error::CoreError;
use cit_core::secrets::SecretStore;

/// Secret-store key holding the PHC-encoded Argon2id hash of the PIN.
pub const PIN_SECRET_KEY: &str = "pin-hash";
pub const PIN_MIN_LEN: usize = 4;
pub const PIN_MAX_LEN: usize = 8;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SecurityStatus {
    pub has_pin: bool,
    pub locked: bool,
}

fn hasher() -> Argon2<'static> {
    // Argon2id v1.3 with the crate's recommended parameters (19 MiB, 2 passes).
    Argon2::new(Algorithm::Argon2id, Version::V0x13, Params::default())
}

/// PINs are 4 to 8 ASCII digits. Returns a user-friendly Arabic error.
pub fn validate_pin(pin: &str) -> Result<(), CoreError> {
    if !(PIN_MIN_LEN..=PIN_MAX_LEN).contains(&pin.len()) || !pin.bytes().all(|b| b.is_ascii_digit())
    {
        return Err(CoreError::Other(format!(
            "رمز القفل يجب أن يتكون من {PIN_MIN_LEN} إلى {PIN_MAX_LEN} أرقام فقط."
        )));
    }
    Ok(())
}

/// Whether a PIN hash is stored for this Windows user.
pub fn has_pin(secrets: &dyn SecretStore) -> Result<bool, CoreError> {
    Ok(secrets
        .get(PIN_SECRET_KEY)?
        .is_some_and(|v| !v.trim().is_empty()))
}

/// 32 random bytes from the OS RNG (UUID v4 uses `getrandom`).
fn random_salt() -> Result<SaltString, CoreError> {
    let mut bytes = [0u8; 32];
    bytes[..16].copy_from_slice(uuid::Uuid::new_v4().as_bytes());
    bytes[16..].copy_from_slice(uuid::Uuid::new_v4().as_bytes());
    SaltString::encode_b64(&bytes)
        .map_err(|e| CoreError::Other(format!("تعذر توليد ملح القفل: {e}")))
}

/// Hash and store a new PIN. Replaces any previous PIN.
pub fn set_pin(secrets: &dyn SecretStore, pin: &str) -> Result<(), CoreError> {
    validate_pin(pin)?;
    let salt = random_salt()?;
    let hash = hasher()
        .hash_password(pin.as_bytes(), &salt)
        .map_err(|e| CoreError::Other(format!("تعذر تأمين رمز القفل: {e}")))?;
    secrets.set(PIN_SECRET_KEY, &hash.to_string())
}

/// Constant-time verification of a PIN attempt against the stored hash.
/// Malformed input returns `Ok(false)` instead of an error.
pub fn verify_pin(secrets: &dyn SecretStore, pin: &str) -> Result<bool, CoreError> {
    if validate_pin(pin).is_err() {
        return Ok(false);
    }
    let Some(stored) = secrets.get(PIN_SECRET_KEY)? else {
        return Ok(false);
    };
    let parsed =
        PasswordHash::new(&stored).map_err(|_| CoreError::secret("رمز القفل المحفوظ غير صالح"))?;
    Ok(hasher().verify_password(pin.as_bytes(), &parsed).is_ok())
}

/// Remove the stored PIN hash (no recovery once forgotten).
pub fn clear_pin(secrets: &dyn SecretStore) -> Result<(), CoreError> {
    secrets.delete(PIN_SECRET_KEY)
}

#[cfg(test)]
mod tests {
    use super::*;
    use cit_core::secrets::MemorySecretStore;

    #[test]
    fn pin_round_trip_and_hash_is_not_plaintext() {
        let store = MemorySecretStore::new();
        assert!(!has_pin(&store).unwrap());
        set_pin(&store, "1234").unwrap();
        assert!(has_pin(&store).unwrap());
        let stored = store.get(PIN_SECRET_KEY).unwrap().unwrap();
        assert_ne!(stored, "1234");
        assert!(stored.starts_with("$argon2id$"));
        assert!(verify_pin(&store, "1234").unwrap());
        assert!(!verify_pin(&store, "1235").unwrap());
        assert!(!verify_pin(&store, "abcd").unwrap());
        assert!(!verify_pin(&store, "123").unwrap());
        clear_pin(&store).unwrap();
        assert!(!has_pin(&store).unwrap());
        assert!(!verify_pin(&store, "1234").unwrap());
    }

    #[test]
    fn pin_validation_is_strict() {
        assert!(validate_pin("1234").is_ok());
        assert!(validate_pin("12345678").is_ok());
        assert!(validate_pin("123").is_err());
        assert!(validate_pin("123456789").is_err());
        assert!(validate_pin("12a4").is_err());
        assert!(validate_pin("١٢٣٤").is_err());
        assert!(validate_pin("").is_err());
        let store = MemorySecretStore::new();
        assert!(set_pin(&store, "12").is_err());
        assert!(!has_pin(&store).unwrap());
    }

    #[test]
    fn changing_pin_invalidates_old_one() {
        let store = MemorySecretStore::new();
        set_pin(&store, "1111").unwrap();
        set_pin(&store, "2222").unwrap();
        assert!(!verify_pin(&store, "1111").unwrap());
        assert!(verify_pin(&store, "2222").unwrap());
    }
}
