//! The language and the formats follow the account (T8.2.7, PRD `UX9`).
#![allow(clippy::expect_used, clippy::unwrap_used)]

use client_core::contracts::identity::{CurrentUser, DateFormat};
use client_core::i18n::{Language, Localization};

fn device(tags: &[&str]) -> Localization {
    Localization::new(&tags.iter().map(|tag| (*tag).to_owned()).collect::<Vec<_>>())
}

fn user(locale: &str, date_format: &str) -> CurrentUser {
    serde_json::from_value(serde_json::json!({
        "id": "0198f0a0-0000-7000-8000-000000000001",
        "email": "ada@example.com",
        "username": "ada",
        "display_name": "ada",
        "avatar_url": null,
        "timezone": "Europe/Istanbul",
        "locale": locale,
        "date_format": date_format,
        "created_at": "2026-12-01T00:00:00Z",
        "email_verified": true,
    }))
    .unwrap()
}

#[test]
fn tags_are_reduced_to_a_language() {
    for (tag, language) in [
        ("tr", Some(Language::Turkish)),
        ("en-US", Some(Language::English)),
        ("EN_gb", Some(Language::English)),
        ("de-DE", None),
        ("", None),
    ] {
        assert_eq!(Language::from_tag(tag), language, "{tag:?}");
    }
}

#[test]
fn signed_out_the_first_known_device_language_applies() {
    let language = |tags: &[&str]| device(tags).current().language;
    assert_eq!(language(&["de-DE", "en-US", "tr-TR"]), Language::English);
    assert_eq!(language(&["de-DE"]), Language::Turkish);
    assert_eq!(language(&[]), Language::Turkish);
}

#[test]
fn the_account_decides_and_listeners_hear_only_real_changes() {
    let localization = device(&["tr-TR"]);
    let mut changes = localization.subscribe();

    localization.follow(Some(&user("en-US", "mm/dd/yyyy")));
    assert!(changes.has_changed().unwrap());
    let locale = *changes.borrow_and_update();
    assert_eq!(locale.language, Language::English);
    assert_eq!(locale.date_format, DateFormat::MonthDayYear);

    localization.follow(Some(&user("en", "mm/dd/yyyy")));
    assert!(!changes.has_changed().unwrap());

    // A language the interface does not have: the device's.
    localization.follow(Some(&user("fr", "yyyy-mm-dd")));
    assert_eq!(localization.current().language, Language::Turkish);

    localization.follow(None);
    assert_eq!(localization.current().date_format, DateFormat::DayMonthYear);
}
