//! The chosen theme on the whole window (T8.3.1, `UX8`).
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::sync::Arc;
use std::time::Duration;

use chrono::{Local, TimeDelta, TimeZone};
use client_app::ThemeSwitch;
use client_core::i18n::Locale;
use client_core::preferences::{DevicePreferences, Theme};
use client_testing::TestClock;
use client_testing::ui::{self, Look};
use client_ui::shell::{AppWindow, Appearance};
use slint::ComponentHandle;

const MINUTE: Duration = Duration::from_secs(60);

fn window() -> AppWindow {
    ui::start();
    client_app::window(Locale::default()).unwrap()
}

/// What is really drawn, not what was asked for.
fn evening(window: &AppWindow) -> bool {
    ui::set_shape(window, ui::Shape::Narrow);
    let picture = window.window().take_snapshot().unwrap();
    let ground = picture.as_slice()[0];
    let evening = match (ground.r, ground.g, ground.b) {
        (0xF7, 0xF4, 0xEE) => false,
        (0x16, 0x13, 0x0F) => true,
        _ => panic!("{ground:?} is not the design's ground"),
    };
    assert_eq!(window.global::<Appearance<'_>>().get_evening(), evening);
    evening
}

fn preferences(theme: Theme) -> DevicePreferences {
    let preferences = DevicePreferences::load(None);
    preferences.update(|it| it.theme = theme);
    preferences
}

/// The device's clock shows this hour and minute.
fn clock(hour: u32, minute: u32) -> TestClock {
    let now = Local.with_ymd_and_hms(2026, 12, 13, hour, minute, 0);
    TestClock::at(&now.unwrap().to_rfc3339())
}

#[test]
fn automatic_changes_while_the_app_is_open() {
    let window = window();
    let clock = clock(18, 59);
    let _switch = ThemeSwitch::new(
        &window,
        preferences(Theme::Automatic),
        Arc::new(clock.clone()),
    );
    let pass = |time: Duration| {
        clock.advance(TimeDelta::from_std(time).unwrap());
        ui::advance(time);
    };
    // The system's look does not matter.
    ui::set_look(Look::Evening);
    assert!(!evening(&window));
    pass(MINUTE - Duration::from_secs(1));
    assert!(!evening(&window));
    pass(Duration::from_secs(1));
    assert!(evening(&window), "19:00");
    pass(12 * 60 * MINUTE - Duration::from_secs(1));
    assert!(evening(&window));
    pass(Duration::from_secs(1));
    assert!(!evening(&window), "07:00");
    pass(12 * 60 * MINUTE);
    assert!(evening(&window), "19:00 on the next day");
}

#[test]
fn after_a_sleep_the_hour_is_looked_at_again() {
    let window = window();
    let clock = clock(12, 0);
    let switch = ThemeSwitch::new(
        &window,
        preferences(Theme::Automatic),
        Arc::new(clock.clone()),
    );
    // The timers slept as well.
    clock.advance(TimeDelta::hours(9));
    assert!(!evening(&window));
    switch.refresh();
    assert!(evening(&window));
}

#[test]
fn the_system_is_followed_until_another_theme_is_chosen() {
    let window = window();
    let preferences = preferences(Theme::System);
    let switch = ThemeSwitch::new(&window, preferences.clone(), Arc::new(clock(12, 0)));
    for (look, expected) in [(Look::Evening, true), (Look::Day, false)] {
        ui::set_look(look);
        assert_eq!(evening(&window), expected);
    }
    for (theme, expected) in [(Theme::Evening, true), (Theme::Day, false)] {
        preferences.update(|it| it.theme = theme);
        switch.refresh();
        for look in [Look::Evening, Look::Day] {
            ui::set_look(look);
            assert_eq!(evening(&window), expected, "{theme:?} on {look:?}");
        }
    }
    // Back to the system, which has changed in the meantime.
    ui::set_look(Look::Evening);
    preferences.update(|it| it.theme = Theme::System);
    switch.refresh();
    assert!(evening(&window));
}
