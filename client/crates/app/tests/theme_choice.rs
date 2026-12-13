//! A choice in the settings reaches the open window (T8.3.1, `UX8`). Alone in its file: it needs an
//! event loop.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::sync::Arc;

use client_app::ThemeSwitch;
use client_core::clock::SystemClock;
use client_core::i18n::Locale;
use client_core::preferences::{DevicePreferences, Theme};
use client_ui::shell::{Appearance, Look};
use slint::ComponentHandle;

#[test]
fn a_choice_is_shown_at_once() {
    i_slint_backend_testing::init_integration_test_with_system_time();
    let window = client_app::window(Locale::default()).unwrap();
    let preferences = DevicePreferences::load(None);
    let switch = ThemeSwitch::new(&window, preferences.clone(), Arc::new(SystemClock));
    switch.follow().unwrap();
    assert_eq!(window.global::<Appearance<'_>>().get_look(), Look::System);

    preferences.update(|it| it.theme = Theme::Evening);
    let handle = window.clone_strong();
    slint::spawn_local(async move {
        // The listener was started first and has had its turn.
        assert_eq!(handle.global::<Appearance<'_>>().get_look(), Look::Evening);
        slint::quit_event_loop().unwrap();
    })
    .unwrap();
    slint::run_event_loop_until_quit().unwrap();
    assert!(window.global::<Appearance<'_>>().get_evening());
}
