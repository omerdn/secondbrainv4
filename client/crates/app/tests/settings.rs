//! Settings and the account (T8.4.5, PRD `UX6`, `UX8`, `UX9`, `HS2`, `HS3`, `HS6`) against a fake
//! server.
#![allow(clippy::expect_used, clippy::unwrap_used)]

mod support;

use std::rc::Rc;

use client_core::preferences::Theme;
use client_ui::settings::{ExportState, Settings};
use client_ui::shell::Navigation;
use serde_json::json;
use slint::{ComponentHandle, Model};
use support::{Trial, start_signed_in, user};

// The window's event loop belongs to one thread for the whole run, so the cases run one after the
// other in one test, each with its own window and server.
#[test]
fn settings_window() {
    i_slint_backend_testing::init_integration_test_with_system_time();
    ux6_the_user_menu_opens_the_settings_and_signs_out();
    ux8_the_theme_is_kept_on_this_device();
    ux9_the_language_and_date_format_belong_to_the_account();
    hs6_username_and_password();
    hs3_the_export_is_fetched_by_the_browser();
    hs2_shared_items_can_be_handed_over_before_deleting();
    modules_are_switched_on_the_server();
    about_names_the_version_and_the_libraries();
}

fn settings(trial: &Trial) -> Settings<'_> {
    trial.window.global::<Settings<'_>>()
}

fn open(trial: &Rc<Trial>) {
    trial.backend.set(
        "GET /modules",
        json!([
            { "key": "budget", "enabled": false, "available": false },
            { "key": "calories", "enabled": true, "available": true }
        ]),
    );
    trial.backend.set("GET /account/exports", json!(null));
    trial.backend.set(
        "GET /account/deletion",
        json!({ "requested_at": null, "deletes_at": null }),
    );
    trial.backend.set("GET /account/shared-items", json!([]));
    trial.window.global::<Navigation<'_>>().invoke_user_chose(0);
    trial.until(|trial| trial.says("Ayarlar") && trial.says("Genel"));
    trial.until(|trial| settings(trial).get_username() == "ada");
}

fn ux6_the_user_menu_opens_the_settings_and_signs_out() {
    let trial = start_signed_in();
    assert_eq!(
        trial.window.global::<Navigation<'_>>().get_user_name(),
        "ada"
    );
    assert!(trial.says("Hesap menüsü, ada"));
    open(&trial);
    settings(&trial).set_open(false);
    trial.until(|trial| !trial.says("Genel"));

    trial.backend.reply("POST /auth/logout", 204, json!(null));
    trial.window.global::<Navigation<'_>>().invoke_user_chose(1);
    trial.until(|trial| trial.says("Çıkış yapılsın mı?"));
    settings(&trial).invoke_sign_out();
    trial.until(|trial| trial.page() == client_ui::account::AccountPage::Login);
    assert_eq!(trial.backend.asked("POST /auth/logout"), 1);
}

fn ux8_the_theme_is_kept_on_this_device() {
    let trial = start_signed_in();
    open(&trial);
    settings(&trial).invoke_theme_chosen(2);
    assert_eq!(trial.preferences.current().theme, Theme::Evening);
    assert_eq!(settings(&trial).get_theme(), 2);
}

fn ux9_the_language_and_date_format_belong_to_the_account() {
    let trial = start_signed_in();
    open(&trial);
    let mut english = user();
    english["locale"] = json!("en");
    english["date_format"] = json!("yyyy-mm-dd");
    trial.backend.set("PATCH /me", english);
    settings(&trial).invoke_language_chosen(1);
    trial.until(|trial| settings(trial).get_language() == 1);
    assert_eq!(settings(&trial).get_date_format(), 3);
    assert_eq!(
        trial.signing.localization.current().language,
        client_core::i18n::Language::English
    );

    trial.backend.refuse("PATCH /me", 500, "internal");
    settings(&trial).invoke_date_format_chosen(0);
    trial.until(|trial| trial.says("Tarih biçimi değiştirilemedi. Tekrar dene."));
    // The choice stays what the account has.
    assert_eq!(settings(&trial).get_date_format(), 3);
}

fn hs6_username_and_password() {
    let trial = start_signed_in();
    open(&trial);
    settings(&trial).invoke_save_username("a b".into());
    trial.until(|trial| trial.says("Yalnız harf, rakam, . ve _ kullanabilirsin; boşluk olmaz."));
    assert_eq!(trial.backend.asked("PATCH /me"), 0);

    trial.backend.reply(
        "PATCH /me",
        422,
        json!({ "error": { "code": "validation_failed", "message": "m",
            "fields": [{ "field": "username", "code": "taken", "message": "m" }] } }),
    );
    settings(&trial).invoke_save_username("grace".into());
    trial.until(|trial| trial.says("Bu kullanıcı adı alınmış."));

    let mut renamed = user();
    renamed["username"] = json!("grace");
    trial.backend.set("PATCH /me", renamed);
    settings(&trial).invoke_save_username("grace".into());
    trial.until(|trial| trial.says("Kullanıcı adın değişti."));
    assert_eq!(
        trial.window.global::<Navigation<'_>>().get_user_name(),
        "grace"
    );

    settings(&trial).invoke_change_password("".into(), "short".into());
    trial.until(|trial| trial.says("Bu alan zorunlu."));
    assert_eq!(trial.backend.asked("POST /auth/password/change"), 0);
    trial.backend.reply(
        "POST /auth/password/change",
        422,
        json!({ "error": { "code": "validation_failed", "message": "m",
            "fields": [{ "field": "current_password", "code": "invalid", "message": "m" }] } }),
    );
    settings(&trial).invoke_change_password("wrong".into(), "12345678".into());
    trial.until(|trial| {
        trial.says("Mevcut şifre yanlış. Google veya Apple ile kaydolduysan şifren yoktur.")
    });
    trial
        .backend
        .reply("POST /auth/password/change", 204, json!(null));
    settings(&trial).invoke_change_password("right".into(), "12345678".into());
    trial.until(|trial| trial.says("Şifren değişti. Diğer cihazlardaki oturumların kapandı."));
}

fn hs3_the_export_is_fetched_by_the_browser() {
    let trial = start_signed_in();
    open(&trial);
    let export = |status: &str| {
        json!({
            "id": "0198f0a0-0000-7000-8000-0000000000e1", "status": status,
            "created_at": "2026-12-17T08:00:00Z", "expires_at": "2026-12-18T08:00:00Z",
            "json_path": if status == "ready" { json!("/exports/t/routune.json") } else { json!(null) },
            "markdown_path": if status == "ready" { json!("/exports/t/routune.md") } else { json!(null) }
        })
    };
    trial
        .backend
        .reply("POST /account/exports", 202, export("pending"));
    // Far down in the window: what the buttons do is called directly.
    settings(&trial).invoke_request_export();
    trial.until(|trial| settings(trial).get_export_state() == ExportState::Pending);
    trial.backend.set("GET /account/exports", export("ready"));
    trial.until(|trial| settings(trial).get_export_state() == ExportState::Ready);
    settings(&trial).invoke_download(true);
    let expected = format!("{}/exports/t/routune.md", trial.backend.origin());
    assert_eq!(*trial.opened.borrow(), [expected]);
}

fn hs2_shared_items_can_be_handed_over_before_deleting() {
    let trial = start_signed_in();
    open(&trial);
    trial.backend.set(
        "GET /account/shared-items",
        json!([{ "item_id": "0198f0a0-0000-7000-8000-0000000000a1", "kind": "goal",
            "title": "Maraton", "heir_id": "0198f0a0-0000-7000-8000-0000000000b2",
            "heir_name": "grace" }]),
    );
    // Opened again: everything is read anew.
    settings(&trial).invoke_opened();
    trial.until(|trial| settings(trial).get_shared().row_count() == 1);
    trial.backend.reply(
        "PUT /items/0198f0a0-0000-7000-8000-0000000000a1/owner",
        204,
        json!(null),
    );
    trial.backend.set("GET /account/shared-items", json!([]));
    settings(&trial).invoke_transfer(0);
    trial.until(|trial| settings(trial).get_shared().row_count() == 0);
    assert_eq!(
        trial
            .backend
            .asked("PUT /items/0198f0a0-0000-7000-8000-0000000000a1/owner"),
        1
    );

    trial.backend.set(
        "POST /account/deletion",
        json!({ "requested_at": "2026-12-17T08:00:00Z", "deletes_at": "2027-01-16T08:00:00Z" }),
    );
    settings(&trial).invoke_request_deletion();
    trial.until(|trial| settings(trial).get_deletes_on() == "16.01.2027");
    trial.backend.set(
        "DELETE /account/deletion",
        json!({ "requested_at": null, "deletes_at": null }),
    );
    settings(&trial).invoke_cancel_deletion();
    trial.until(|trial| settings(trial).get_deletes_on().is_empty());
}

fn modules_are_switched_on_the_server() {
    let trial = start_signed_in();
    open(&trial);
    trial.until(|trial| settings(trial).get_modules().row_count() == 2);
    trial.backend.set(
        "PUT /modules/budget",
        json!({ "key": "budget", "enabled": true, "available": true }),
    );
    trial.backend.set(
        "GET /modules",
        json!([
            { "key": "budget", "enabled": true, "available": true },
            { "key": "calories", "enabled": true, "available": true }
        ]),
    );
    settings(&trial).invoke_module_switched("budget".into(), true);
    trial.until(|trial| {
        use slint::Model;
        settings(trial)
            .get_modules()
            .iter()
            .all(|module| module.enabled)
    });
    assert_eq!(trial.backend.asked("PUT /modules/budget"), 1);
}

fn about_names_the_version_and_the_libraries() {
    let trial = start_signed_in();
    open(&trial);
    assert_eq!(settings(&trial).get_version(), client_core::VERSION);
    assert!(settings(&trial).get_licenses().contains(
        "slint: GPL-3.0-only OR LicenseRef-Slint-Royalty-free-2.0 OR LicenseRef-Slint-Software-3.0"
    ));
}
