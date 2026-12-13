//! Messages at the bottom of the window (T8.3.4): how long they stay and what can be done with them.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use client_testing::ui;
use client_ui::shell::AppWindow;
use client_ui::toasts::{Toast, Toasts};
use slint::ComponentHandle;

fn window() -> (AppWindow, Toasts) {
    ui::start();
    let window = AppWindow::new().unwrap();
    window.show().unwrap();
    let toasts = Toasts::new(&window);
    (window, toasts)
}

fn seconds(seconds: f32) {
    ui::advance(Duration::from_secs_f32(seconds));
}

fn shown(window: &AppWindow, message: &str) -> bool {
    !ui::elements(window, message).is_empty()
}

#[test]
fn a_message_stays_for_five_seconds() {
    let (window, toasts) = window();
    toasts.show(Toast::done("Bitti"));
    seconds(2.0);
    toasts.show(Toast::info("Bağlantı koptu"));
    seconds(2.9);
    assert!(shown(&window, "Bitti"));
    seconds(0.2);
    assert!(!shown(&window, "Bitti"));
    assert!(shown(&window, "Bağlantı koptu"));
    seconds(2.0);
    assert!(!shown(&window, "Bağlantı koptu"));
}

#[test]
fn it_waits_while_the_pointer_is_on_it() {
    let (window, toasts) = window();
    toasts.show(Toast::done("Bitti"));
    let message = ui::elements(&window, "Bitti").remove(0);
    ui::hover(&window, &message);
    seconds(0.1);
    seconds(20.0);
    assert!(shown(&window, "Bitti"));
    // Nor does one that comes meanwhile.
    toasts.show(Toast::done("Bu da"));
    seconds(20.0);
    assert!(shown(&window, "Bu da"));
    let away = slint::platform::WindowEvent::PointerExited;
    window.window().dispatch_event(away);
    seconds(0.1);
    seconds(5.1);
    assert!(!shown(&window, "Bitti") && !shown(&window, "Bu da"));
}

#[test]
fn an_action_runs_once_and_closes_it() {
    let (window, toasts) = window();
    let undone = Rc::new(Cell::new(0));
    let count = Rc::clone(&undone);
    let again = toasts.clone();
    toasts.show(Toast::done("Bitti").action("Geri al", move || {
        count.set(count.get() + 1);
        // An action may tell something itself.
        again.show(Toast::info("Geri alındı"));
    }));
    ui::click(&ui::element(&window, "Geri al"));
    assert_eq!(undone.get(), 1);
    assert!(!shown(&window, "Bitti"));
    assert!(shown(&window, "Geri alındı"));
}

#[test]
fn three_are_shown_and_a_press_takes_one_away() {
    let (window, toasts) = window();
    for message in ["Bir", "İki", "Üç", "Dört"] {
        toasts.show(Toast::info(message));
    }
    assert!(!shown(&window, "Bir") && shown(&window, "İki") && shown(&window, "Dört"));
    ui::click(&ui::element(&window, "Üç"));
    assert!(!shown(&window, "Üç") && shown(&window, "Dört"));
    let id = toasts.show(Toast::failed("Kaydedilemedi"));
    toasts.dismiss(id);
    toasts.dismiss(id);
    assert!(!shown(&window, "Kaydedilemedi"));
}
