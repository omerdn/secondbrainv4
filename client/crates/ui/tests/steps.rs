//! Creating step by step (PRD `UX11`, T8.4.7) and a detail panel that asks before unsaved changes
//! are lost (`UX3`).
#![cfg(debug_assertions)] // `build.rs` writes the window only then.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::time::Duration;

use client_testing::ui;
use slint::platform::Key;
use slint::{ComponentHandle, Model};

// The compiler's output, not ours.
#[allow(
    dead_code,
    unsafe_code,
    unreachable_pub,
    rust_2018_idioms,
    clippy::all,
    clippy::todo,
    clippy::unwrap_used
)]
mod window {
    include!(concat!(env!("OUT_DIR"), "/steps.rs"));
}
use window::{Steps, Texts};

fn settle() {
    ui::advance(Duration::from_millis(400));
}

fn steps() -> Steps {
    ui::start();
    let window = Steps::new().unwrap();
    window.global::<Texts<'_>>().on_lookup(|_, key, values| {
        let value = |name: &str| {
            values
                .iter()
                .find(|value| value.name == name)
                .map(|value| value.value.to_string())
                .unwrap_or_default()
        };
        match key.as_str() {
            "common.close" => "Kapat".into(),
            "wizard.cancel" => "Vazgeç".into(),
            "wizard.back" => "Geri".into(),
            "wizard.next" => "İleri".into(),
            "detail.discard.keep" => "Düzenlemeye dön".into(),
            "detail.discard.action" => "Kaydetmeden kapat".into(),
            "wizard.progress" => format!("Adım {} / {}", value("current"), value("total")).into(),
            _ => "?".into(),
        }
    });
    window.show().unwrap();
    settle();
    window
}

/// ⌘Return on a Mac, Ctrl+Enter elsewhere: Slint calls both `control`.
fn command_enter(window: &Steps) {
    let control: slint::SharedString = Key::Control.into();
    let events = window.window();
    events.dispatch_event(slint::platform::WindowEvent::KeyPressed {
        text: control.clone(),
    });
    ui::press(window, Key::Return);
    events.dispatch_event(slint::platform::WindowEvent::KeyReleased { text: control });
}

#[test]
fn ux11_the_last_step_shows_every_field_and_creates() {
    let window = steps();
    window.invoke_show_wizard();
    settle();
    assert_eq!(window.get_open(), "adımlar");
    assert!(!ui::elements(&window, "Adım 1 / 3").is_empty());
    // Nothing to go on with until the name is written.
    ui::click(&ui::element(&window, "İleri"));
    assert_eq!(window.get_step(), 0);
    window.set_name("Sunum".into());
    ui::click(&ui::element(&window, "İleri"));
    assert_eq!(window.get_step(), 1);
    assert!(ui::elements(&window, "Ad").is_empty());
    // "Geri" goes back a step and leaves the window open.
    ui::click(&ui::element(&window, "Geri"));
    assert_eq!(window.get_step(), 0);
    assert_eq!(window.get_open(), "adımlar");
    ui::click(&ui::element(&window, "İleri"));
    // ⌘Return / Ctrl+Enter goes on, as the button does.
    command_enter(&window);
    assert_eq!(window.get_step(), 2);
    assert!(window.get_reviewing());
    assert!(!ui::elements(&window, "Adım 3 / 3").is_empty());
    // Everything can still be changed on the last step.
    assert!(!ui::elements(&window, "Ad").is_empty());
    assert!(!ui::elements(&window, "Açıklama").is_empty());
    ui::click(&ui::element(&window, "Oluştur"));
    assert_eq!(window.get_log(), "oluştur:Sunum");
    settle();
    assert_eq!(window.get_open(), "");
}

#[test]
fn ux3_unsaved_changes_are_asked_about() {
    let window = steps();
    let asking = |window: &Steps| !ui::elements(window, "Kaydetmeden kapat").is_empty();
    // Without changes Esc closes it.
    window.invoke_show_panel();
    settle();
    ui::press(&window, Key::Escape);
    settle();
    assert_eq!(window.get_open(), "");
    window.invoke_show_panel();
    settle();
    ui::click(&ui::element(&window, "Kapat"));
    settle();
    assert_eq!(window.get_open(), "");

    window.invoke_show_panel();
    settle();
    window.set_changed(true);
    for close in [
        |window: &Steps| ui::press(window, Key::Escape),
        |window: &Steps| ui::press(window, Key::Back),
        |window: &Steps| ui::click(&ui::element(window, "Kapat")),
    ] {
        close(&window);
        settle();
        assert!(asking(&window));
        ui::click(&ui::element(&window, "Düzenlemeye dön"));
        settle();
        assert!(!asking(&window));
        assert_eq!(window.get_open(), "panel");
        assert!(window.get_changed());
    }
    ui::press(&window, Key::Escape);
    settle();
    ui::click(&ui::element(&window, "Kaydetmeden kapat"));
    settle();
    assert_eq!(window.get_open(), "");
    assert!(!window.get_changed());
}
