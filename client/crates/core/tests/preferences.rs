//! What the device remembers (T8.2.10; `E7`, `UX8`).
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::fs;

use client_core::preferences::{DevicePreferences, Preferences, Theme};
use serde_json::{Value, json};
use uuid::Uuid;

#[test]
fn tags_are_remembered_per_user() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("preferences.json");
    let [ada, bob, tag] = [Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4()];
    DevicePreferences::load(Some(file.clone())).update(|it| {
        it.selected_tags.entry(ada).or_default().insert(tag);
    });
    let tags = DevicePreferences::load(Some(file)).current().selected_tags;
    assert!(tags[&ada].contains(&tag));
    assert!(!tags.contains_key(&bob));
}

#[test]
fn damaged_or_foreign_files_do_no_harm() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("preferences.json");
    let load = |content: &str| {
        fs::write(&file, content).unwrap();
        DevicePreferences::load(Some(file.clone())).current()
    };
    for damaged in ["", "{\"theme\":\"ev", "[]", "null"] {
        assert_eq!(load(damaged), Preferences::default(), "{damaged}");
    }
    // A newer version's theme does not cost the tags, and the other way round.
    let ada = Uuid::new_v4();
    let newer = load(
        &json!({ "theme": "midnight", "selected_tags": { ada.to_string(): [] }, "x": 1 })
            .to_string(),
    );
    assert_eq!(newer.theme, Theme::System);
    assert!(newer.selected_tags.contains_key(&ada));
    assert_eq!(
        load(r#"{"theme":"day","selected_tags":7}"#).theme,
        Theme::Day
    );
}

#[test]
fn followers_hear_only_real_changes() {
    let preferences = DevicePreferences::load(None);
    let mut changes = preferences.subscribe();
    preferences.update(|it| it.theme = Theme::System);
    assert!(!changes.has_changed().unwrap());
    preferences.clone().update(|it| it.theme = Theme::Day);
    assert!(changes.has_changed().unwrap());
    assert_eq!(changes.borrow_and_update().theme, Theme::Day);
}

/// The file is not encrypted: choices and ids only. The pattern has no `..`, so a new field has to
/// be thought about here.
#[test]
fn the_file_holds_no_text_of_the_user() {
    let mut preferences = Preferences::default();
    preferences
        .selected_tags
        .insert(Uuid::new_v4(), [Uuid::new_v4()].into());
    // Ids of the notebook and the page, not their titles (`Y6`).
    preferences.notebooks.insert(
        Uuid::new_v4(),
        client_core::notes::Opened {
            notebook: Some(Uuid::new_v4()),
            page: Some(Uuid::new_v4()),
        },
    );
    let Preferences {
        theme: _,
        selected_tags: _,
        notebooks: _,
    } = &preferences;
    fn harmless(value: &Value) -> bool {
        match value {
            Value::String(text) => {
                Uuid::parse_str(text).is_ok()
                    || ["system", "day", "evening", "automatic"].contains(&text.as_str())
            }
            Value::Array(values) => values.iter().all(harmless),
            Value::Object(fields) => fields.values().all(harmless),
            _ => true,
        }
    }
    assert!(harmless(&serde_json::to_value(&preferences).unwrap()));
}
