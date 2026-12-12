//! Windows Credential Manager and Android Keystore, both through `keyring-core`.

use std::collections::HashMap;

use keyring_core::api::CredentialStoreApi;
use keyring_core::{Entry, Error};

use super::StoreError;

impl From<Error> for StoreError {
    fn from(error: Error) -> Self {
        Self(match error {
            // These carry the stored bytes.
            Error::BadEncoding(_) | Error::BadDataFormat(..) => "unreadable entry".to_owned(),
            error => error.to_string(),
        })
    }
}

pub(super) fn load(service: &str, account: &str) -> Result<Option<String>, StoreError> {
    match entry(service, account)?.get_password() {
        Ok(secret) => Ok(Some(secret)),
        Err(Error::NoEntry) => Ok(None),
        Err(error) => Err(error.into()),
    }
}

pub(super) fn save(service: &str, account: &str, secret: &str) -> Result<(), StoreError> {
    Ok(entry(service, account)?.set_password(secret)?)
}

pub(super) fn clear(service: &str, account: &str) -> Result<(), StoreError> {
    match entry(service, account)?.delete_credential() {
        Ok(()) | Err(Error::NoEntry) => Ok(()),
        Err(error) => Err(error.into()),
    }
}

/// Named `account.service`, like the entries of the old desktop app. Stays on this computer instead
/// of following a company account to others.
#[cfg(target_os = "windows")]
fn entry(service: &str, account: &str) -> Result<Entry, Error> {
    let stay = HashMap::from([("persistence", "Local")]);
    windows_native_keyring_store::Store::new()?.build(service, account, Some(&stay))
}

/// An encrypted file in the app's private storage; the key never leaves the Keystore. android-activity
/// has set up what the store needs from Java.
#[cfg(target_os = "android")]
fn entry(service: &str, account: &str) -> Result<Entry, Error> {
    use android_native_keyring_store::Store;

    let settings = HashMap::from([("name", "routune")]);
    let store = match Store::new_with_configuration(&settings) {
        // The file came from a backup or its key is gone: nobody can read it any more.
        Err(Error::BadStoreFormat(_)) => {
            tracing::warn!("the secure storage was unreadable and starts empty");
            Store::delete(&settings)?;
            Store::new_with_configuration(&settings)?
        }
        store => store?,
    };
    store.build(service, account, None)
}
