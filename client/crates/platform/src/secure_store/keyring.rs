//! Windows Credential Manager and Android Keystore, both through `keyring-core`.

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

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

/// Windows loses changes: while the same entry is being read, it can report a write or a removal as
/// done although the old state stays (T8.2.16; measured in CI, never without a reader). So this app
/// makes one call at a time, and because another program may be reading, every change is checked and
/// made again, this many times at most.
const CHANGES: usize = 5;

static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

fn one_at_a_time() -> MutexGuard<'static, ()> {
    ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner)
}

pub(super) fn load(service: &str, account: &str) -> Result<Option<String>, StoreError> {
    let _turn = one_at_a_time();
    read(&entry(service, account)?)
}

pub(super) fn save(service: &str, account: &str, secret: &str) -> Result<(), StoreError> {
    let _turn = one_at_a_time();
    let entry = entry(service, account)?;
    change(&entry, Some(secret), || entry.set_password(secret))
}

pub(super) fn clear(service: &str, account: &str) -> Result<(), StoreError> {
    let _turn = one_at_a_time();
    let entry = entry(service, account)?;
    change(&entry, None, || match entry.delete_credential() {
        Err(Error::NoEntry) => Ok(()),
        result => result,
    })
}

fn read(entry: &Entry) -> Result<Option<String>, StoreError> {
    match entry.get_password() {
        Ok(secret) => Ok(Some(secret)),
        Err(Error::NoEntry) => Ok(None),
        Err(error) => Err(error.into()),
    }
}

/// Makes the change until the entry holds `expected`.
fn change(
    entry: &Entry,
    expected: Option<&str>,
    make: impl Fn() -> Result<(), Error>,
) -> Result<(), StoreError> {
    for _ in 0..CHANGES {
        make()?;
        if cfg!(not(target_os = "windows")) || read(entry)?.as_deref() == expected {
            return Ok(());
        }
    }
    Err(StoreError("the change was lost".to_owned()))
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
