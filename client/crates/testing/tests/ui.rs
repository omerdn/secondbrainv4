//! The tools themselves, on a small window of their own (T8.2.8). Also the example of how to use
//! a screen in a test.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::Duration;

use client_testing::ui::{self, Look, Shape};
use slint::ComponentHandle;
use slint::platform::Key;

// The compiler's output, not ours.
#[allow(
    unsafe_code,
    unreachable_pub,
    rust_2018_idioms,
    clippy::all,
    clippy::todo,
    clippy::unwrap_used
)]
mod sample {
    slint::slint! {
        #[edition = "1.19"]
        import { Palette } from "std-widgets.slint";

        export component Sample inherits Window {
            in-out property <int> presses;
            out property <string> saved;
            out property <bool> is-dark: Palette.color-scheme == ColorScheme.dark;
            out property <length> moved: box.x;
            in property <bool> shifted;

            TouchArea {
                y: 10px;
                height: 40px;
                width: 100px;
                accessible-role: button;
                accessible-label: "Artır";
                clicked => {
                    root.presses += 1;
                    input.focus();
                }
            }

            input := TextInput {
                y: 60px;
                height: 30px;
                accepted => {
                    root.saved = self.text;
                }
            }

            box := Rectangle {
                y: 120px;
                x: root.shifted ? 100px : 0px;
                width: 20px;
                height: 20px;
                background: red;
                animate x { duration: 200ms; }
            }
        }
    }
}
use sample::Sample;

#[test]
fn elements_are_clicked_and_typed_into() {
    ui::start();
    let window = Sample::new().unwrap();
    ui::set_shape(&window, Shape::Narrow);
    let button = ui::element(&window, "Artır");
    ui::click(&button);
    ui::click(&button);
    assert_eq!(window.get_presses(), 2);

    ui::type_text(&window, "ığüşöç İ");
    ui::press(&window, Key::Return);
    assert_eq!(window.get_saved(), "ığüşöç İ");
}

#[test]
fn time_passes_only_when_told() {
    ui::start();
    let window = Sample::new().unwrap();
    // Only a place that was seen before can be left gradually.
    assert!(window.get_moved() < 1.0);
    window.set_shifted(true);
    assert!(window.get_moved() < 1.0);
    ui::advance(Duration::from_millis(100));
    let halfway = window.get_moved();
    assert!(halfway > 1.0 && halfway < 99.0, "{halfway}");
    ui::advance(Duration::from_millis(150));
    assert!(window.get_moved() > 99.0);
}

#[test]
fn the_look_follows_the_system() {
    ui::start();
    let window = Sample::new().unwrap();
    assert!(!window.get_is_dark());
    ui::set_look(Look::Evening);
    assert!(window.get_is_dark());
}

/// A missing reference and a moved box are both noticed.
#[test]
fn a_changed_picture_is_noticed() {
    ui::start();
    let window = Sample::new().unwrap();
    let directory = env!("CARGO_MANIFEST_DIR");
    let check = |name| {
        let result = catch_unwind(AssertUnwindSafe(|| {
            ui::assert_screenshots(&window, directory, name);
        }));
        result.map_err(|panic| *panic.downcast::<String>().unwrap())
    };
    assert_eq!(check("sample"), Ok(()));
    if std::env::var_os("UPDATE_SCREENSHOTS").is_some() {
        return;
    }
    assert!(check("unknown").unwrap_err().contains("no reference"));
    window.set_shifted(true);
    ui::advance(Duration::from_millis(250));
    let problem = check("sample").unwrap_err();
    assert!(problem.contains("pixels changed"), "{problem}");
    assert!(problem.contains("sample-evening-narrow.png"), "{problem}");
    let _ = window.hide();
}
