//! The real secure storage of the computer the tests run on (T8.2.6). Every test uses entries of
//! its own, never the app's.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::time::Duration;

use client_core::session::{Session, SessionState, Token};
use client_platform::secure_store::SecureStore;
use client_platform::session::{TokenStore, keep};

/// Removes the entries even when the test fails.
struct Entries(String);

impl Entries {
    fn new(test: &str) -> Self {
        Self(format!("dev.routune.test.{test}.{}", std::process::id()))
    }

    fn store(&self) -> SecureStore {
        SecureStore::new(&self.0, "session-token")
    }

    fn old(&self) -> String {
        format!("{}.old", self.0)
    }

    fn tokens(&self) -> TokenStore {
        TokenStore::new(&self.0, &self.old())
    }
}

impl Drop for Entries {
    fn drop(&mut self) {
        let _ = self.store().clear();
        let _ = SecureStore::new(self.old(), "session-token").clear();
    }
}

#[test]
fn saves_replaces_and_removes() {
    let entries = Entries::new("roundtrip");
    let store = entries.store();
    assert_eq!(store.load(), Ok(None));
    store.save("first").unwrap();
    store.save("ikinci-ğü").unwrap();
    assert_eq!(store.load().unwrap().as_deref(), Some("ikinci-ğü"));
    store.clear().unwrap();
    assert_eq!(store.load(), Ok(None));
    store.clear().unwrap();
}

/// After an update the app is another program to the Keychain; here `security` plays the old one.
#[cfg(target_os = "macos")]
#[test]
fn an_item_of_another_build_is_replaced_without_a_dialog() {
    let entries = Entries::new("foreign");
    let store = entries.store();
    let created = std::process::Command::new("security")
        .args([
            "add-generic-password",
            "-a",
            "session-token",
            "-w",
            "foreign",
        ])
        .args(["-s", &entries.0])
        .status()
        .unwrap();
    assert!(created.success());
    assert_eq!(store.load(), Ok(None));
    store.save("ours").unwrap();
    assert_eq!(store.load().unwrap().as_deref(), Some("ours"));
}

/// The stored value becomes `expected`.
async fn stored(store: &SecureStore, expected: Option<&str>) {
    for _ in 0..250 {
        if store.load().unwrap().as_deref() == expected {
            return;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("never stored {expected:?}");
}

#[tokio::test]
async fn the_session_survives_a_restart_and_ends_with_a_sign_out() {
    let entries = Entries::new("session");
    let first = Session::new();
    keep(first.clone(), entries.tokens()).await;
    assert_eq!(first.state(), SessionState::SignedOut);
    first.sign_in(Token::new("tok"));
    stored(&entries.store(), Some("tok")).await;

    let second = Session::new();
    keep(second.clone(), entries.tokens()).await;
    assert_eq!(second.token(), Some(Token::new("tok")));
    second.sign_out();
    stored(&entries.store(), None).await;

    let third = Session::new();
    keep(third.clone(), entries.tokens()).await;
    assert_eq!(third.state(), SessionState::SignedOut);
}

#[cfg(target_os = "windows")]
#[tokio::test]
async fn the_old_desktop_apps_session_continues() {
    let entries = Entries::new("old");
    let old = SecureStore::new(entries.old(), "session-token");
    old.save("old-token").unwrap();
    let session = Session::new();
    keep(session.clone(), entries.tokens()).await;
    assert_eq!(session.token(), Some(Token::new("old-token")));
    assert_eq!(
        entries.store().load().unwrap().as_deref(),
        Some("old-token")
    );
    // Signing out is final although the old entry was found first.
    session.sign_out();
    stored(&old, None).await;
    stored(&entries.store(), None).await;
}
