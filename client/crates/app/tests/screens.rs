//! The whole window without a screen (T8.2.8): what it says and how it looks.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use client_core::i18n::{Language, Locale};
use client_testing::ui;

#[test]
fn the_shell_speaks_the_language_of_the_account() {
    ui::start();
    let english = Locale {
        language: Language::English,
        ..Locale::default()
    };
    let window = client_app::window(english).unwrap();
    ui::element(&window, "Tasks");
}

#[test]
fn the_shell_looks_as_agreed() {
    ui::start();
    let window = client_app::window(Locale::default()).unwrap();
    // Not the real one: the picture must survive a release.
    window.set_version("1.2.3".into());
    ui::assert_screenshots(&window, env!("CARGO_MANIFEST_DIR"), "shell");
}
