//! The components of the design system (T8.3.3): every state, how they are used with mouse, finger,
//! keyboard and screen reader, and how they look.
#![cfg(debug_assertions)] // `build.rs` writes the window only then.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::time::Duration;

use client_testing::ui::{self, AccessibleRole, ElementHandle, Look, Picture};
use slint::platform::Key;
use slint::{ComponentHandle, Global, LogicalPosition};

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
    include!(concat!(env!("OUT_DIR"), "/components.rs"));
}
use window::{Appearance, CheckState, Controls, Looks, Texts, Touch, WarningWindow};

const CRATE: &str = env!("CARGO_MANIFEST_DIR");
/// Longer than any change of color.
const SETTLED: Duration = Duration::from_millis(400);

/// What `client-core` does in the application.
fn capitals(text: &str) -> slint::SharedString {
    text.replace('i', "İ").to_uppercase().into()
}

fn speak_turkish<'a, W>(window: &'a W)
where
    W: ComponentHandle,
    Texts<'a>: Global<'a, W>,
{
    let texts = window.global::<Texts<'a>>();
    texts.on_uppercase(|_, text| capitals(&text));
    texts.on_initials_of(|_, name| {
        let words = name.split(' ').filter_map(|word| word.chars().next());
        capitals(&words.collect::<String>())
    });
}

/// What is drawn, and what the pointer is put on, in the order the Tab key goes.
const CONTROLS: &[(&str, &str)] = &[
    ("Kaydet", "Kaydet"),
    ("İptal", "İptal"),
    ("Vazgeç", "Vazgeç"),
    ("+ 1", "+ 1"),
    ("Kalıcı sil", "Kalıcı sil"),
    ("Çöpe at", "Çöpe at"),
    ("Görev ekle", "Görev ekle"),
    ("Küçük", "Küçük"),
    ("Düzenle", "Düzenle"),
    ("Sabitle", "Sabitle"),
    ("Sil", "Sil"),
    ("Kapat", "Kapat"),
    ("Diğer", "Diğer"),
    ("Ad", "Ad"),
    ("Adsız", "Adsız"),
    ("Not", "Not"),
    ("Haftalık plan kartı", "Haftalık plan kartı"),
    ("Kart menüsü", "Kart menüsü"),
    ("ev", "ev"),
    ("iş", "iş"),
    ("tasarım etiketini kaldır", "tasarım etiketini kaldır"),
    ("Tekrarla", "Tekrarla"),
    ("Bitti", "Bitti"),
    ("Kısmen", "Kısmen"),
    ("Bildirimler", "Bildirimler"),
    ("E-posta", "E-posta"),
    ("Görünüm", "Liste"),
];

fn middle(element: &ElementHandle) -> LogicalPosition {
    let (corner, size) = (element.absolute_position(), element.size());
    LogicalPosition::new(corner.x + size.width / 2.0, corner.y + size.height / 2.0)
}

fn all_pictures(window: &Controls) -> Vec<Picture> {
    ui::advance(SETTLED);
    let picture = |shown: &str| {
        let busy = window.get_loading() && shown == "Kaydet";
        let name = if busy { "Kaydediliyor" } else { shown };
        ui::picture_of(window, &ui::element(window, name), 8)
    };
    CONTROLS.iter().map(|(shown, _)| picture(shown)).collect()
}

/// One row for each component; columns: at rest, pointer over it, pressed, keyboard, disabled,
/// loading.
fn states(look: Look) -> Picture {
    let controls = || {
        let window = Controls::new().unwrap();
        speak_turkish(&window);
        window
    };
    ui::set_look(look);
    let window = controls();
    let mut columns = vec![all_pictures(&window)];
    let (mut over, mut pressed, mut focused) = (Vec::new(), Vec::new(), Vec::new());
    for (shown, used) in CONTROLS {
        let shown = ui::element(&window, shown);
        let used = ui::element(&window, used);
        ui::hover(&window, &used);
        ui::advance(SETTLED);
        over.push(ui::picture_of(&window, &shown, 8));
        ui::hold(&window, middle(&used));
        ui::advance(SETTLED);
        pressed.push(ui::picture_of(&window, &shown, 8));
        // Not on it, so nothing is clicked.
        ui::release(&window, LogicalPosition::new(0.0, 0.0));
        ui::advance(SETTLED);
    }
    let window = controls();
    for (shown, _) in CONTROLS {
        ui::press(&window, Key::Tab);
        ui::advance(SETTLED);
        focused.push(ui::picture_of(&window, &ui::element(&window, shown), 8));
    }
    columns.extend([over, pressed, focused]);
    let window = controls();
    window.set_disabled(true);
    columns.push(all_pictures(&window));
    for (state, column) in columns.iter().enumerate().skip(1) {
        for (index, (name, _)) in CONTROLS.iter().enumerate() {
            let same = column[index].as_bytes() == columns[0][index].as_bytes();
            assert!(!same, "{name} does not show state {state}");
        }
    }
    let window = controls();
    window.set_loading(true);
    columns.push(all_pictures(&window));
    let row = |index: usize| columns.iter().map(|it| it[index].clone()).collect();
    ui::table(&(0..CONTROLS.len()).map(row).collect::<Vec<Vec<_>>>())
}

/// Every state is also different from the one at rest, so none is forgotten.
#[test]
fn every_state_looks_as_agreed() {
    ui::start();
    let pictures = [
        ("states-day".to_owned(), states(Look::Day)),
        ("states-evening".to_owned(), states(Look::Evening)),
    ];
    ui::set_look(Look::Day);
    ui::assert_pictures(CRATE, &pictures);
}

#[test]
fn texts_and_surfaces_look_as_agreed() {
    ui::start();
    let window = Looks::new().unwrap();
    speak_turkish(&window);
    let mut face = slint::SharedPixelBuffer::<slint::Rgb8Pixel>::new(40, 80);
    for (index, pixel) in face.make_mut_slice().iter_mut().enumerate() {
        *pixel = if index < 1600 {
            [47, 95, 168]
        } else {
            [233, 162, 59]
        }
        .into();
    }
    window.set_picture(slint::Image::from_rgb8(face));
    ui::assert_screenshots(&window, CRATE, "looks");
}

fn controls() -> Controls {
    ui::start();
    let window = Controls::new().unwrap();
    speak_turkish(&window);
    window
}

#[test]
fn everything_is_used_with_the_mouse() {
    let window = controls();
    for name in [
        "Kaydet",
        "Küçük",
        "Kapat",
        "ev",
        "Tekrarla",
        "Bildirimler",
        "Liste",
    ] {
        ui::click(&ui::element(&window, name));
    }
    assert_eq!(window.get_pressed(), "KaydetKüçükKapatev");
    assert_eq!(window.get_check(), CheckState::On);
    assert!(window.get_on());
    assert_eq!(window.get_tab(), 1);
    ui::click(&ui::element(&window, "Tekrarla"));
    assert_eq!(window.get_check(), CheckState::Off);

    // A button in a card does not open the card.
    window.set_pressed("".into());
    ui::click(&ui::element(&window, "Kart menüsü"));
    assert_eq!(window.get_pressed(), "menü");
    ui::click(&ui::element(&window, "Haftalık plan kartı"));
    assert_eq!(window.get_pressed(), "menükart");
}

#[test]
fn what_is_disabled_or_busy_does_nothing() {
    let window = controls();
    let try_all = || {
        for (_, name) in CONTROLS {
            ui::click(&ui::element(&window, name));
            ui::element(&window, name).invoke_accessible_default_action();
        }
    };
    window.set_disabled(true);
    try_all();
    ui::press(&window, Key::Tab);
    ui::press(&window, ' ');
    assert_eq!(window.get_pressed(), "");
    assert_eq!(window.get_tab(), 0);
    assert!(!window.get_on());
    for (_, name) in CONTROLS {
        let enabled = ui::element(&window, name).accessible_enabled();
        assert_eq!(enabled, Some(false), "{name}");
    }

    window.set_disabled(false);
    window.set_loading(true);
    ui::click(&ui::element(&window, "Kaydediliyor"));
    ui::click(&ui::element(&window, "İptal"));
    assert_eq!(window.get_pressed(), "");
}

#[test]
fn everything_is_used_with_the_keyboard() {
    let window = controls();
    ui::press(&window, Key::Tab);
    ui::press(&window, ' ');
    ui::press(&window, Key::Return);
    assert_eq!(window.get_pressed(), "KaydetKaydet");
    let field = CONTROLS.iter().position(|it| it.0 == "Ad").unwrap();
    for _ in 0..field {
        ui::press(&window, Key::Tab);
    }
    ui::type_text(&window, "çalış İ");
    ui::press(&window, Key::Return);
    assert_eq!(window.get_typed(), "çalış İ");
    assert_eq!(window.get_accepted(), "çalış İ");

    for _ in field..CONTROLS.len() - 1 {
        ui::press(&window, Key::Tab);
    }
    let tab_after = |key: Key| {
        ui::press(&window, key);
        window.get_tab()
    };
    assert_eq!(tab_after(Key::RightArrow), 1);
    assert_eq!(tab_after(Key::End), 2);
    assert_eq!(tab_after(Key::RightArrow), 2, "there is nothing after it");
    assert_eq!(tab_after(Key::LeftArrow), 1);
    assert_eq!(tab_after(Key::Home), 0);
}

#[test]
fn a_screen_reader_knows_what_everything_is() {
    let window = controls();
    let is = |name: &str, role| {
        let element = ui::element(&window, name);
        assert_eq!(element.accessible_role(), Some(role), "{name}");
        element
    };
    is("Kaydet", AccessibleRole::Button).invoke_accessible_default_action();
    assert_eq!(window.get_pressed(), "Kaydet");
    is("Düzenle", AccessibleRole::Button);
    let pinned = is("Sabitle", AccessibleRole::Button);
    assert_eq!(pinned.accessible_item_selected(), Some(true));

    let check = is("Tekrarla", AccessibleRole::Checkbox);
    assert_eq!(check.accessible_checked(), Some(false));
    check.invoke_accessible_default_action();
    assert_eq!(check.accessible_checked(), Some(true));
    let switch = is("Bildirimler", AccessibleRole::Switch);
    switch.invoke_accessible_default_action();
    assert_eq!(switch.accessible_checked(), Some(true));

    is("Görünüm", AccessibleRole::TabList);
    let tab = is("Takvim", AccessibleRole::Tab);
    assert_eq!(tab.accessible_item_index(), Some(2));
    tab.invoke_accessible_default_action();
    assert_eq!(tab.accessible_item_selected(), Some(true));

    let field = is("Ad", AccessibleRole::TextInput);
    assert_eq!(
        field.accessible_placeholder_text().unwrap(),
        "Ne yapılacak?"
    );
    field.set_accessible_value("Plan");
    assert_eq!(window.get_typed(), "Plan");
    let wrong = is("Adsız", AccessibleRole::TextInput);
    assert_eq!(
        wrong.accessible_description().unwrap(),
        "Görevin bir adı olmalı."
    );
}

/// On a phone everything is at least 44 points large for the finger, however it is drawn.
#[test]
fn a_finger_finds_everything() {
    let window = controls();
    window.global::<Touch<'_>>().set_finger(true);
    let clicks = |name: &str, x: f32, y: f32| {
        let center = middle(&ui::element(&window, name));
        let position = LogicalPosition::new(center.x + x, center.y + y);
        let before = window.get_pressed();
        ui::hold(&window, position);
        ui::release(&window, position);
        window.get_pressed() != before
    };
    for name in ["Küçük", "Kapat", "ev"] {
        for (x, y) in [(0.0, -21.5), (0.0, 21.5), (-21.5, 0.0), (21.5, 0.0)] {
            assert!(clicks(name, x, y), "{name} at {x}, {y}");
        }
        assert!(!clicks(name, 0.0, 23.0), "{name} is not larger than needed");
    }
    for (_, name) in CONTROLS {
        let size = ui::element(&window, name).size();
        // Lower ones are widened; see above and `Pressable`.
        assert!(
            size.height >= 24.0 && size.width >= 24.0,
            "{name}: {size:?}"
        );
    }

    window.global::<Touch<'_>>().set_finger(false);
    assert!(!clicks("Kapat", 0.0, 21.0), "a mouse needs no help");
}

#[test]
fn a_field_grows_and_keeps_the_cursor_in_sight() {
    let window = controls();
    ui::element(&window, "Ad").set_accessible_value("uzun ".repeat(60));
    let wide = ui::element(&window, "Ad").size();
    ui::click(&ui::element(&window, "Not"));
    let before = ui::element(&window, "Not").size().height;
    for _ in 0..4 {
        ui::press(&window, Key::Return);
    }
    ui::advance(SETTLED);
    assert!(ui::element(&window, "Not").size().height >= before + 2.0 * 24.0);
    // The long line is inside its field.
    assert_eq!(ui::element(&window, "Ad").size(), wide);
    assert!(wide.width < 460.0);
}

#[test]
fn a_warning_comes_and_goes() {
    ui::start();
    let window = WarningWindow::new().unwrap();
    let seen = || ui::elements(&window, "Bitiş, başlangıçtan önce olamaz.").len() == 1;
    assert!(!seen());
    assert!(window.get_taken() < 1.0);
    window.invoke_show();
    ui::advance(Duration::from_millis(50));
    assert!(seen());
    ui::advance(Duration::from_millis(2900));
    assert!(seen());
    ui::advance(Duration::from_millis(100));
    ui::advance(SETTLED);
    assert!(!seen(), "it goes by itself after 3 seconds");

    window.invoke_show();
    ui::advance(SETTLED);
    window.invoke_dismiss();
    ui::advance(SETTLED);
    assert!(!seen());
}

/// Icon buttons in a source that have no label of their own.
fn without_label(source: &str) -> usize {
    let code: String = source
        .lines()
        .map(|line| line.split("//").next().unwrap_or_default())
        .collect::<Vec<_>>()
        .join("\n");
    // `MenuButton` is one, too; "inherits IconButton {" is where it is made.
    let code = code.replace("inherits IconButton {", "");
    let buttons = ["IconButton {", "MenuButton {"];
    let buttons = buttons.iter().flat_map(|it| code.split(it).skip(1));
    buttons
        .filter(|rest| {
            let mut depth = 0;
            let own: String = rest
                .chars()
                .take_while(|it| {
                    depth += i32::from(*it == '{') - i32::from(*it == '}');
                    depth >= 0
                })
                .collect();
            let mut depth = 0;
            let labelled = own.lines().any(|line| {
                let line = line.trim();
                let label = line.strip_prefix("label:").map(str::trim);
                let found = depth == 0 && label.is_some_and(|it| it != "\"\";");
                depth += line.matches('{').count();
                depth -= line.matches('}').count();
                found
            });
            !labelled
        })
        .count()
}

/// PRD `UX1`. The program itself cannot demand it: Slint has no required properties.
#[test]
fn no_icon_button_is_without_a_label() {
    let mut folders = vec![std::path::Path::new(CRATE).join("slint")];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|it| it == "slint") {
                let source = std::fs::read_to_string(&path).unwrap();
                assert_eq!(without_label(&source), 0, "{}", path.display());
            }
        }
    }
    assert_eq!(without_label(include_str!("components.slint")), 0);
    for (source, missing) in [
        ("IconButton {\n icon: Icons.add;\n label: root.name;\n}", 0),
        ("IconButton {\n icon: Icons.add;\n}", 1),
        ("IconButton {\n icon: Icons.add;\n label: \"\";\n}", 1),
        ("IconButton {\n // label: \"Ekle\";\n}", 1),
        ("IconButton {\n Text {\n label: \"Ekle\";\n }\n}", 1),
    ] {
        assert_eq!(without_label(source), missing, "{source}");
    }
}

/// Every control is reached with Tab alone, in the order the page is read, and Shift+Tab goes the
/// same way back (T8.3.7, PRD `UX1`).
#[test]
fn the_keyboard_reaches_everything_in_reading_order() {
    let window = controls();
    let order = ui::tab_order(&window);
    assert!(!order.is_empty());
    assert_eq!(
        ui::out_of_keyboard_reach(&window, &order),
        Vec::<String>::new()
    );
    assert_eq!(
        ui::against_reading_order(&window, &order),
        Vec::<String>::new(),
        "{order:?}"
    );
    let mut back = ui::back_tab_order(&window);
    back.reverse();
    back.rotate_right(1);
    let mut forth = order.clone();
    forth.rotate_left(order.iter().position(|it| *it == back[0]).unwrap());
    assert_eq!(back, forth);
}

/// Twice the usual text, the most the system can ask for (T8.3.7): what holds text grows with it, and
/// nothing is smaller than the design. The picture of it is `large-text-pickers.png`.
#[test]
fn large_text_still_fits() {
    let window = controls();
    window
        .window()
        .set_size(slint::LogicalSize::new(700.0, 2000.0));
    window.show().unwrap();
    ui::advance(SETTLED);
    let measured = ["Kaydet", "Küçük", "ev", "Ad"];
    let usual: Vec<f32> = measured
        .iter()
        .map(|label| ui::element(&window, label).size().height)
        .collect();
    window.global::<Appearance<'_>>().set_text_scale(2.0);
    ui::advance(SETTLED);
    for (label, before) in measured.iter().zip(usual) {
        let after = ui::element(&window, label).size().height;
        assert!(after > before * 1.3, "{label}: {before} became {after}");
    }
    // Smaller text never makes a control smaller than the design.
    window.global::<Appearance<'_>>().set_text_scale(0.85);
    ui::advance(SETTLED);
    assert_eq!(ui::element(&window, "Kaydet").size().height, 44.0);
    assert_eq!(ui::element(&window, "Küçük").size().height, 36.0);
}
