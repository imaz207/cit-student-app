//! Optional screen-lock PIN.
//!
//! The PIN itself is never stored: only an Argon2id hash (PHC string with a
//! random salt from the OS RNG) lives in the OS secret store (Windows
//! Credential Manager) under the `pin-hash` key. The frontend only learns
//! whether a PIN is configured and whether the app is locked.
//!
//! This is a screen lock for the app, not disk encryption and not a
//! replacement for the Windows account password.

use std::sync::Mutex;

use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::{Algorithm, Argon2, Params, Version};
use serde::Serialize;

use cit_core::error::CoreError;
use cit_core::secrets::SecretStore;

/// Secret-store key holding the PHC-encoded Argon2id hash of the PIN.
pub const PIN_SECRET_KEY: &str = "pin-hash";
pub const PIN_MIN_LEN: usize = 4;
pub const PIN_MAX_LEN: usize = 8;

/// Wrong PINs allowed before exponential throttling starts.
pub const PIN_THROTTLE_FREE_ATTEMPTS: u32 = 3;
/// First throttle delay and its upper bound.
pub const PIN_THROTTLE_BASE_SECS: i64 = 2;
pub const PIN_THROTTLE_CAP_SECS: i64 = 300;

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

/// Outcome of a throttled PIN verification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PinOutcome {
    Correct,
    Wrong { retry_after_secs: Option<i64> },
    Throttled { retry_after_secs: i64 },
}

#[derive(Debug, Default)]
struct PinThrottleState {
    failures: u32,
    blocked_until: i64,
}

/// In-memory PIN attempt throttle. State is intentionally not persisted so
/// restarting the app does not lock the legitimate owner out, while a running
/// app enforces exponential delays after repeated wrong PINs. The clock is an
/// explicit parameter so tests can drive it deterministically.
#[derive(Debug, Default)]
pub struct PinThrottle {
    state: Mutex<PinThrottleState>,
}

/// Delay (seconds) after `failures` consecutive genuine wrong PINs. Attempts
/// within the free allowance are not delayed.
pub fn throttle_delay_secs(failures: u32) -> i64 {
    if failures <= PIN_THROTTLE_FREE_ATTEMPTS {
        return 0;
    }
    let exponent = (failures - PIN_THROTTLE_FREE_ATTEMPTS - 1).min(20);
    PIN_THROTTLE_BASE_SECS
        .saturating_mul(1i64 << exponent)
        .min(PIN_THROTTLE_CAP_SECS)
}

impl PinThrottle {
    pub fn new() -> Self {
        Self::default()
    }

    /// Check + verify + record in one locked step. Secret-store or stored-hash
    /// errors propagate without changing the throttle state, so an OS/backend
    /// failure can never accumulate lockout or unlock the app.
    pub fn verify(
        &self,
        secrets: &dyn SecretStore,
        pin: &str,
        now: i64,
    ) -> Result<PinOutcome, CoreError> {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if state.blocked_until > now {
            return Ok(PinOutcome::Throttled {
                retry_after_secs: state.blocked_until - now,
            });
        }
        if state.blocked_until != 0 {
            state.blocked_until = 0;
        }
        // Malformed PINs are rejected without counting as a wrong attempt.
        if validate_pin(pin).is_err() {
            return Ok(PinOutcome::Wrong {
                retry_after_secs: None,
            });
        }
        let ok = verify_pin(secrets, pin)?;
        if ok {
            *state = PinThrottleState::default();
            return Ok(PinOutcome::Correct);
        }
        state.failures = state.failures.saturating_add(1);
        let delay = throttle_delay_secs(state.failures);
        if delay > 0 {
            state.blocked_until = now.saturating_add(delay);
            Ok(PinOutcome::Wrong {
                retry_after_secs: Some(delay),
            })
        } else {
            Ok(PinOutcome::Wrong {
                retry_after_secs: None,
            })
        }
    }

    pub fn reset(&self) {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        *state = PinThrottleState::default();
    }

    /// Remaining wait in seconds, if currently throttled.
    pub fn retry_after(&self, now: i64) -> Option<i64> {
        let state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        (state.blocked_until > now).then_some(state.blocked_until - now)
    }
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

    struct FailingSecretStore;

    impl SecretStore for FailingSecretStore {
        fn get(&self, _key: &str) -> Result<Option<String>, CoreError> {
            Err(CoreError::secret("backend unavailable"))
        }
        fn set(&self, _key: &str, _value: &str) -> Result<(), CoreError> {
            Err(CoreError::secret("backend unavailable"))
        }
        fn delete(&self, _key: &str) -> Result<(), CoreError> {
            Err(CoreError::secret("backend unavailable"))
        }
    }

    #[test]
    fn pin_throttle_backs_off_exponentially_and_resets_on_success() {
        let store = MemorySecretStore::new();
        set_pin(&store, "1234").unwrap();
        let throttle = PinThrottle::new();
        let now = 1_000;

        // First three wrong attempts are not delayed.
        for i in 0..PIN_THROTTLE_FREE_ATTEMPTS {
            assert_eq!(
                throttle.verify(&store, "0000", now).unwrap(),
                PinOutcome::Wrong {
                    retry_after_secs: None
                }
            );
            assert_eq!(throttle.retry_after(now), None, "attempt {i}");
        }
        // 4th wrong attempt starts a 2s delay.
        assert_eq!(
            throttle.verify(&store, "0000", now).unwrap(),
            PinOutcome::Wrong {
                retry_after_secs: Some(2)
            }
        );
        assert_eq!(throttle.retry_after(now), Some(2));
        // While blocked even the correct PIN is refused (no verification).
        assert_eq!(
            throttle.verify(&store, "1234", now + 1).unwrap(),
            PinOutcome::Throttled {
                retry_after_secs: 1
            }
        );
        // After the delay, a 5th wrong attempt doubles to 4s.
        assert_eq!(
            throttle.verify(&store, "0000", now + 2).unwrap(),
            PinOutcome::Wrong {
                retry_after_secs: Some(4)
            }
        );
        // After that delay the correct PIN succeeds and resets everything.
        assert_eq!(
            throttle.verify(&store, "1234", now + 6).unwrap(),
            PinOutcome::Correct
        );
        assert_eq!(throttle.retry_after(now + 6), None);
        assert_eq!(
            throttle.verify(&store, "0000", now + 6).unwrap(),
            PinOutcome::Wrong {
                retry_after_secs: None
            }
        );
    }

    #[test]
    fn pin_throttle_delay_is_capped_and_malformed_input_does_not_count() {
        assert_eq!(throttle_delay_secs(0), 0);
        assert_eq!(throttle_delay_secs(PIN_THROTTLE_FREE_ATTEMPTS), 0);
        assert_eq!(throttle_delay_secs(PIN_THROTTLE_FREE_ATTEMPTS + 1), 2);
        assert_eq!(throttle_delay_secs(PIN_THROTTLE_FREE_ATTEMPTS + 2), 4);
        assert_eq!(
            throttle_delay_secs(PIN_THROTTLE_FREE_ATTEMPTS + 100),
            PIN_THROTTLE_CAP_SECS
        );

        let store = MemorySecretStore::new();
        set_pin(&store, "1234").unwrap();
        let throttle = PinThrottle::new();
        for _ in 0..10 {
            assert_eq!(
                throttle.verify(&store, "abc", 100).unwrap(),
                PinOutcome::Wrong {
                    retry_after_secs: None
                }
            );
        }
        assert_eq!(throttle.retry_after(100), None);
    }

    #[test]
    fn pin_throttle_secret_store_error_fails_closed_without_counting() {
        let throttle = PinThrottle::new();
        for _ in 0..10 {
            assert!(throttle.verify(&FailingSecretStore, "1234", 500).is_err());
        }
        assert_eq!(throttle.retry_after(500), None);

        // A failing store does not bypass an active throttle either.
        let store = MemorySecretStore::new();
        set_pin(&store, "1234").unwrap();
        for _ in 0..PIN_THROTTLE_FREE_ATTEMPTS {
            let _ = throttle.verify(&store, "0000", 1_000).unwrap();
        }
        assert_eq!(
            throttle.verify(&store, "0000", 1_000).unwrap(),
            PinOutcome::Wrong {
                retry_after_secs: Some(2)
            }
        );
        assert_eq!(
            throttle.verify(&FailingSecretStore, "1234", 1_001).unwrap(),
            PinOutcome::Throttled {
                retry_after_secs: 1
            }
        );
    }
}
