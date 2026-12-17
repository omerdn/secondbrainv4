//! Gives the texts of `client-core` to the `.slint` files and keeps their language current.

use client_core::i18n::{Key, Language, Locale, Localization};
use client_ui::shell::values::Dates;
use client_ui::shell::{AppWindow, TextValue, Texts};
use slint::{ComponentHandle, Model, ModelRc, SharedString};

/// Connects `Texts` of the window.
pub(crate) fn connect<W>(window: &W, locale: Locale)
where
    W: ComponentHandle,
    for<'a> Texts<'a>: slint::Global<'a, W>,
    for<'a> Dates<'a>: slint::Global<'a, W>,
{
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
    texts.on_uppercase(|language, text| language_of(&language).uppercase(&text).into());
    texts.on_initials_of(|language, name| language_of(&language).initials(&name).into());
    set_locale(window, locale);
}

/// Changes the language and the date format of the window with the account's, without a restart. Needs an event loop.
pub fn follow(window: &AppWindow, localization: &Localization) -> Result<(), slint::PlatformError> {
    let mut changes = localization.subscribe();
    let window = window.as_weak();
    slint::spawn_local(async move {
        while changes.changed().await.is_ok() {
            let Some(window) = window.upgrade() else {
                return;
            };
            let locale = *changes.borrow_and_update();
            set_locale(&window, locale);
        }
    })
    .map_err(|error| slint::PlatformError::Other(error.to_string()))?;
    Ok(())
}

fn set_locale<W>(window: &W, locale: Locale)
where
    W: ComponentHandle,
    for<'a> Texts<'a>: slint::Global<'a, W>,
    for<'a> Dates<'a>: slint::Global<'a, W>,
{
    let texts = window.global::<Texts<'_>>();
    texts.set_language(locale.language.tag().into());
    let dates = window.global::<Dates<'_>>();
    dates.set_format(locale.date_format_tag().into());
}

pub(crate) fn language_of(tag: &str) -> Language {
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
