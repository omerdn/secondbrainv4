//! Gives the texts of `client-core` to the `.slint` files and keeps their language current.

use client_core::i18n::{Key, Language, Localization};
use client_ui::shell::{AppWindow, TextValue, Texts};
use slint::{ComponentHandle, Model, ModelRc, SharedString};

/// Connects `Texts` of the window. The language changes while the window is open, without a restart.
pub fn connect(
    window: &AppWindow,
    localization: &Localization,
) -> Result<(), slint::PlatformError> {
    let texts = window.global::<Texts<'_>>();
    texts.on_lookup(|language, key, values| {
        write(&key, &values, |key, values| {
            language_of(&language).fill(key, values)
        })
    });
    texts.on_lookup_count(|language, key, count, values| {
        write(&key, &values, |key, values| {
            language_of(&language).count(key, count.into(), values)
        })
    });

    let mut changes = localization.subscribe();
    texts.set_language(changes.borrow_and_update().language.tag().into());
    let window = window.as_weak();
    slint::spawn_local(async move {
        while changes.changed().await.is_ok() {
            let Some(window) = window.upgrade() else {
                return;
            };
            let language = changes.borrow_and_update().language;
            window
                .global::<Texts<'_>>()
                .set_language(language.tag().into());
        }
    })
    .map_err(|error| slint::PlatformError::Other(error.to_string()))?;
    Ok(())
}

fn language_of(tag: &str) -> Language {
    Language::from_tag(tag).unwrap_or_default()
}

fn write(
    key: &str,
    values: &ModelRc<TextValue>,
    text: impl FnOnce(Key, &[(&str, &str)]) -> String,
) -> SharedString {
    let Some(key) = Key::find(key) else {
        tracing::error!(key, "a screen asks for a text that does not exist");
        return SharedString::new();
    };
    let values: Vec<TextValue> = values.iter().collect();
    let values: Vec<_> = values
        .iter()
        .map(|value| (value.name.as_str(), value.value.as_str()))
        .collect();
    text(key, &values).into()
}
