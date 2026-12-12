//! The operating system's storage for secrets (ADR-0020, ARCHITECTURE §15): Keychain on macOS and
//! iOS, Credential Manager on Windows, a Keystore key on Android.
//!
//! There is no fallback: where the storage does not work, saving fails and the secret is not
//! written anywhere else. No call ever opens a system dialog. Calls can take a while; never make
//! them on the interface thread.

use std::fmt;

#[cfg(any(target_os = "macos", target_os = "ios"))]
#[path = "apple.rs"]
mod system;
#[cfg(any(target_os = "windows", target_os = "android"))]
#[path = "keyring.rs"]
mod system;

/// One secret in the secure storage.
#[derive(Debug, Clone)]
pub struct SecureStore {
    service: String,
    account: String,
}

/// The secure storage did not do what was asked. Never contains the secret.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoreError(String);

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "secure storage: {}", self.0)
    }
}

impl std::error::Error for StoreError {}

impl StoreError {
    /// The thread that asked did not finish.
    pub(crate) fn interrupted() -> Self {
        Self("interrupted".to_owned())
    }
}

impl SecureStore {
    /// The secret named `account` of `service`. Nothing is read or written yet.
    pub fn new(service: impl Into<String>, account: impl Into<String>) -> Self {
        Self {
            service: service.into(),
            account: account.into(),
        }
    }

    /// The stored secret. `None` if there is none, or if it belongs to another build of this app
    /// and the system would have to ask the user first (macOS).
    pub fn load(&self) -> Result<Option<String>, StoreError> {
        system::load(&self.service, &self.account)
    }

    /// Stores the secret, replacing an earlier one, whichever build wrote it.
    pub fn save(&self, secret: &str) -> Result<(), StoreError> {
        system::save(&self.service, &self.account, secret)
    }

    /// Removes the secret. It is fine if there is none.
    pub fn clear(&self) -> Result<(), StoreError> {
        system::clear(&self.service, &self.account)
    }
}
