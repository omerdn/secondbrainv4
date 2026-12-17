//! Whether the app can be used (T8.4.4, PRD `BP1`–`BP3`, ADR-0023): no connection at the start,
//! a lost connection while it runs, and a version the server no longer accepts.
#![allow(clippy::expect_used, clippy::unwrap_used)]

mod support;

use std::time::Duration;

use client_app::account;
use client_core::api::Platform;
use client_ui::account::AccountPage;
use client_ui::status::LinkState;
use serde_json::json;
use support::{signed_in, start, start_with};

// The window's event loop belongs to one thread for the whole run, so the cases run one after the
// other in one test, each with its own window and server.
#[test]
fn status_screens() {
    i_slint_backend_testing::init_integration_test_with_system_time();
    bp1_without_a_connection_nothing_of_the_app_is_shown();
    bp2_bp3_a_lost_connection_covers_the_app_and_keeps_the_form();
    an_older_version_than_the_server_accepts_must_be_updated();
    a_newer_or_unknown_version_goes_on();
}

fn bp1_without_a_connection_nothing_of_the_app_is_shown() {
    let trial = start_with(Platform::MacOs, |backend| backend.offline(true));
    trial.until(|trial| trial.link() == LinkState::Blocked);
    assert!(trial.says("Bağlantı yok"));
    assert!(trial.says("İnternet bağlantını kontrol edip tekrar dene."));
    // The sign-in page is behind it, not merely covered.
    assert!(!trial.says("E-posta"));

    trial.press("Tekrar dene");
    trial.until(|trial| trial.link() == LinkState::Blocked);
    assert!(!trial.says("E-posta"));

    trial.backend.offline(false);
    trial.press("Tekrar dene");
    trial.until(|trial| trial.link() == LinkState::Online);
    assert!(!trial.says("Bağlantı yok"));
    trial.until(|trial| trial.says("E-posta"));
}

fn bp2_bp3_a_lost_connection_covers_the_app_and_keeps_the_form() {
    let trial = start();
    trial.backend.set("POST /auth/login", signed_in());
    trial.fill("E-posta", "ada@example.com");
    trial.fill("Şifre", "secret");
    trial.press("Giriş yap");
    trial.until(|trial| trial.page() == AccountPage::None);
    // A form with something typed in it: a new password, from a link.
    account::open_address(
        &trial.signing,
        &trial.navigator,
        "routune://reset-password?token=t",
    );
    trial.until(|trial| trial.page() == AccountPage::Reset);
    trial.fill("Yeni şifre", "12345678");

    trial.backend.offline(true);
    trial.until(|trial| trial.link() == LinkState::Reconnecting);
    assert!(trial.says("Bağlantı koptu, yeniden bağlanılıyor…"));
    assert!(trial.says("Bağlantı gelince kaldığın yerden devam edebilirsin."));

    trial.backend.offline(false);
    trial.until(|trial| trial.link() == LinkState::Online);
    assert!(!trial.says("Bağlantı koptu, yeniden bağlanılıyor…"));
    assert_eq!(trial.value("Yeni şifre"), "12345678");
}

fn an_older_version_than_the_server_accepts_must_be_updated() {
    let trial = start_with(Platform::Android, |backend| {
        backend.set(
            "GET /client/policy",
            json!({
                "ios": { "min_version": null, "download_url": null },
                "android": { "min_version": "0.4.0", "download_url": "https://example.com/new" },
                "desktop": { "min_version": null, "download_url": null }
            }),
        );
    });
    trial.until(|trial| trial.update_required());
    assert!(trial.says("Yeni sürüm gerekli"));
    assert!(!trial.says("E-posta"));
    trial.press("Yeni sürümü indir");
    assert_eq!(*trial.opened.borrow(), ["https://example.com/new"]);
}

fn a_newer_or_unknown_version_goes_on() {
    let trial = start_with(Platform::MacOs, |backend| {
        backend.set(
            "GET /client/policy",
            json!({
                "ios": { "min_version": "9.0.0", "download_url": null },
                "android": { "min_version": "9.0.0", "download_url": null },
                "desktop": { "min_version": "0.3.0", "download_url": null }
            }),
        );
    });
    trial.until(|trial| trial.link() == LinkState::Online);
    trial.until(|trial| trial.backend.asked("GET /client/policy") == 1);
    trial.pause(Duration::from_millis(300));
    assert!(!trial.update_required());
    trial.until(|trial| trial.says("E-posta"));
}
