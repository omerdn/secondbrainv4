//! Keychain.
//!
//! macOS: the login keychain, because the newer one needs a paid developer identity (ADR-0026). An
//! item belongs to the build that wrote it, recognised by its signature. Without such an identity
//! every release is a stranger to the items of the one before. Measured (T8.2.6): it can neither
//! read them nor delete them by query, and overwriting succeeds but leaves the item unreadable.
//! Deleting by reference works, so [`save`] always does that first.

use security_framework::base::Error;
use security_framework::passwords::{PasswordOptions, generic_password};

use super::StoreError;

const NOT_FOUND: i32 = -25300;
/// Another build's item: "wrong passphrase", or "interaction not allowed".
#[cfg(target_os = "macos")]
const NOT_OURS: [i32; 2] = [-25293, -25308];

impl From<Error> for StoreError {
    fn from(error: Error) -> Self {
        Self(format!("Keychain error {}", error.code()))
    }
}

pub(super) fn load(service: &str, account: &str) -> Result<Option<String>, StoreError> {
    #[cfg(target_os = "macos")]
    let _no_dialogs = no_dialogs()?;
    match generic_password(PasswordOptions::new_generic_password(service, account)) {
        Ok(secret) => String::from_utf8(secret)
            .map(Some)
            .map_err(|_| StoreError("the Keychain item is not text".to_owned())),
        Err(error) if error.code() == NOT_FOUND => Ok(None),
        #[cfg(target_os = "macos")]
        Err(error) if NOT_OURS.contains(&error.code()) => {
            tracing::info!("the Keychain item belongs to another build");
            Ok(None)
        }
        Err(error) => Err(error.into()),
    }
}

#[cfg(target_os = "macos")]
pub(super) fn save(service: &str, account: &str, secret: &str) -> Result<(), StoreError> {
    use security_framework::passwords::set_generic_password;

    clear(service, account)?;
    let _no_dialogs = no_dialogs()?;
    Ok(set_generic_password(service, account, secret.as_bytes())?)
}

/// Readable only while the device is unlocked, and never moved to another device by a backup.
#[cfg(target_os = "ios")]
pub(super) fn save(service: &str, account: &str, secret: &str) -> Result<(), StoreError> {
    use security_framework::access_control::{ProtectionMode, SecAccessControl};
    use security_framework::passwords::set_generic_password_options;

    clear(service, account)?;
    let mode = ProtectionMode::AccessibleWhenUnlockedThisDeviceOnly;
    let mut options = PasswordOptions::new_generic_password(service, account);
    options.set_access_control(SecAccessControl::create_with_protection(Some(mode), 0)?);
    Ok(set_generic_password_options(secret.as_bytes(), options)?)
}

#[cfg(target_os = "macos")]
pub(super) fn clear(service: &str, account: &str) -> Result<(), StoreError> {
    use security_framework::item::{ItemClass, ItemSearchOptions, Reference, SearchResult};

    let _no_dialogs = no_dialogs()?;
    let found = ItemSearchOptions::new()
        .class(ItemClass::generic_password())
        .service(service)
        .account(account)
        .load_refs(true)
        .search();
    let items = match found {
        Ok(items) => items,
        Err(error) if error.code() == NOT_FOUND => return Ok(()),
        Err(error) => return Err(error.into()),
    };
    for item in items {
        if let SearchResult::Ref(Reference::KeychainItem(item)) = item {
            item.delete();
        }
    }
    Ok(())
}

#[cfg(target_os = "ios")]
pub(super) fn clear(service: &str, account: &str) -> Result<(), StoreError> {
    match security_framework::passwords::delete_generic_password(service, account) {
        Err(error) if error.code() != NOT_FOUND => Err(error.into()),
        _ => Ok(()),
    }
}

/// While this lives, what would need a question fails instead. The setting belongs to the whole
/// process and ends with the first lock that is dropped, so only one may exist at a time.
#[cfg(target_os = "macos")]
struct NoDialogs {
    // Dropped in this order.
    _setting: security_framework::os::macos::keychain::KeychainUserInteractionLock,
    _turn: std::sync::MutexGuard<'static, ()>,
}

#[cfg(target_os = "macos")]
fn no_dialogs() -> Result<NoDialogs, StoreError> {
    use std::sync::{Mutex, PoisonError};

    static TURN: Mutex<()> = Mutex::new(());
    let turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    Ok(NoDialogs {
        _setting: security_framework::os::macos::keychain::SecKeychain::disable_user_interaction()?,
        _turn: turn,
    })
}
