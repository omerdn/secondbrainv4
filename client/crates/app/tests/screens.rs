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

/// `UX6`: a window over the app on a wide screen, the whole screen on a narrow one (T8.4.5).
#[test]
fn the_settings_look_as_agreed() {
    use client_ui::settings::{Choice, ModuleRow, Settings};
    use slint::{ComponentHandle, ModelRc, VecModel};

    ui::start();
    let window = client_app::window(Locale::default()).unwrap();
    let settings = window.global::<Settings<'_>>();
    settings.set_username("ada".into());
    settings.set_version("1.2.3".into());
    settings.set_modules(ModelRc::new(VecModel::from(vec![
        ModuleRow {
            key: "budget".into(),
            enabled: true,
        },
        ModuleRow {
            key: "calories".into(),
            enabled: false,
        },
    ])));
    settings.set_date_formats(ModelRc::new(VecModel::from(vec![Choice {
        text: "GG.AA.YYYY".into(),
        ..Choice::default()
    }])));
    settings.set_date_format(0);
    settings.set_open(true);
    ui::assert_screenshots(&window, env!("CARGO_MANIFEST_DIR"), "settings");
}
