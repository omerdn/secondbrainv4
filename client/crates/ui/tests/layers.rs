//! What lies over the page (T8.3.4, PRD `UX3`, `UX4`, `UX7`): how it opens and closes, where the
//! focus goes, that it stays inside the window, and how it looks.
#![cfg(debug_assertions)] // `build.rs` writes the window only then.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::rc::Rc;
use std::time::Duration;

use client_testing::ui::{self, AccessibleRole, ElementHandle, Look, Shape};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, LogicalSize, ModelRc, VecModel};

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
    include!(concat!(env!("OUT_DIR"), "/layers.rs"));
}
use window::{Layers, Texts, ToastRow, ToastTone, Toasts, Touch};

const CRATE: &str = env!("CARGO_MANIFEST_DIR");
/// Longer than any entrance.
const SETTLED: Duration = Duration::from_millis(400);

fn settle() {
    ui::advance(SETTLED);
}

fn layers() -> Layers {
    ui::start();
    let window = Layers::new().unwrap();
    let texts = window.global::<Texts<'_>>();
    texts.on_lookup(|_, key, _| {
        let text = match key.as_str() {
            "common.close" => "Kapat",
            "common.cut" => "Kes",
            "common.copy" => "Kopyala",
            "common.paste" => "Yapıştır",
            "common.selectAll" => "Tümünü seç",
            _ => "?",
        };
        text.into()
    });
    window.show().unwrap();
    settle();
    window
}

/// The name of a layer and how it is opened.
type Opening = (&'static str, fn(&Layers));
const ALL: &[Opening] = &[
    ("pencere", |window| window.invoke_show_dialog()),
    ("alt sayfa", |window| window.invoke_show_sheet()),
    ("onay", |window| window.invoke_show_confirm()),
    ("panel", |window| window.invoke_show_panel()),
    ("çekmece", |window| window.invoke_show_drawer()),
    ("menü", |window| {
        ui::click(&ui::element(window, "Diğer"));
    }),
];

fn middle(element: &ElementHandle) -> LogicalPosition {
    let (corner, size) = (element.absolute_position(), element.size());
    LogicalPosition::new(corner.x + size.width / 2.0, corner.y + size.height / 2.0)
}

fn press_at(window: &Layers, position: LogicalPosition) {
    ui::hold(window, position);
    ui::release(window, position);
}

#[test]
fn everything_closes_the_same_ways() {
    let window = layers();
    for shape in [Shape::Wide, Shape::Narrow] {
        ui::set_shape(&window, shape);
        settle();
        for (name, open) in ALL {
            for key in [Key::Escape, Key::Back] {
                open(&window);
                settle();
                assert_eq!(window.get_open(), *name);
                ui::press(&window, key);
                settle();
                assert_eq!(window.get_open(), "", "{name} in {shape:?}");
            }
            // A full screen has nothing beside it.
            let full = shape == Shape::Narrow && ["pencere", "panel"].contains(name);
            if !full {
                open(&window);
                settle();
                let right = window.window().size().width as f32 - 4.0;
                let x = if *name == "panel" { 4.0 } else { right };
                press_at(&window, LogicalPosition::new(x, 4.0));
                settle();
                assert_eq!(window.get_open(), "", "{name} in {shape:?}, pressed beside");
            }
        }
    }
    assert_eq!(window.get_log(), "", "nothing below was pressed");
}

#[test]
fn a_press_inside_keeps_it_open() {
    let window = layers();
    window.invoke_show_dialog();
    settle();
    ui::click(&ui::element(&window, "Alt görev 1"));
    assert_eq!(window.get_open(), "pencere");
    ui::click(&ui::element(&window, "Kapat"));
    settle();
    assert_eq!(window.get_open(), "");
}

#[test]
fn the_focus_comes_back_to_what_opened_it() {
    let window = layers();
    ui::press(&window, Key::Tab);
    assert_eq!(window.get_focused(), "Aç");
    ui::press(&window, Key::Return);
    settle();
    assert_eq!(window.get_open(), "pencere");
    // It never leaves the dialog: there are five things in it.
    for _ in 0..12 {
        ui::press(&window, Key::Tab);
        assert_eq!(window.get_focused(), "");
    }
    ui::press(&window, Key::Escape);
    settle();
    assert_eq!(window.get_focused(), "Aç");

    ui::press(&window, Key::Tab);
    ui::press(&window, Key::Return);
    settle();
    assert_eq!(window.get_open(), "menü");
    // "Sil…" opens another layer; closing that one leads to the button, too.
    ui::press(&window, Key::DownArrow);
    ui::press(&window, Key::DownArrow);
    ui::press(&window, Key::Return);
    settle();
    assert_eq!(window.get_open(), "onay");
    ui::press(&window, Key::Escape);
    settle();
    assert_eq!(window.get_focused(), "Diğer");
}

#[test]
fn a_question_starts_on_the_harmless_answer() {
    let window = layers();
    window.invoke_show_confirm();
    settle();
    ui::press(&window, Key::Return);
    settle();
    assert_eq!(
        (window.get_open(), window.get_log()),
        ("".into(), "".into())
    );

    window.invoke_show_confirm();
    settle();
    ui::press(&window, Key::Tab);
    ui::press(&window, Key::Return);
    settle();
    assert_eq!(window.get_log(), "silindi");
    assert_eq!(window.get_open(), "");
}

#[test]
fn a_menu_is_used_with_the_keyboard() {
    let window = layers();
    let menu = |keys: &[Key]| {
        window.set_log("".into());
        ui::click(&ui::element(&window, "Diğer"));
        settle();
        for key in keys {
            ui::press(&window, *key);
        }
        settle();
        window.get_log()
    };
    assert_eq!(menu(&[Key::DownArrow, Key::Return]), "0");
    assert_eq!(menu(&[Key::End, Key::Return]), "4");
    // Over the line, then around.
    assert_eq!(menu(&[Key::End, Key::DownArrow, Key::Return]), "0");
    assert_eq!(menu(&[Key::UpArrow, Key::UpArrow]), "");
    assert_eq!(window.get_open(), "menü");
    // "Sütuna taşı" cannot be chosen.
    ui::press(&window, Key::Return);
    assert_eq!(
        (window.get_open(), window.get_log()),
        ("menü".into(), "".into())
    );
    let entry = ui::element(&window, "Çöpe at");
    assert_eq!(entry.accessible_role(), Some(AccessibleRole::ListItem));
    ui::click(&entry);
    settle();
    assert_eq!(
        (window.get_open(), window.get_log()),
        ("".into(), "4".into())
    );
}

#[test]
fn a_menu_works_inside_a_dialog() {
    let window = layers();
    window.invoke_show_dialog();
    settle();
    ui::click(&ui::element(&window, "Alan ekle"));
    settle();
    ui::press(&window, Key::Escape);
    settle();
    assert_eq!(window.get_open(), "pencere", "only the menu closed");
    ui::click(&ui::element(&window, "Alan ekle"));
    settle();
    ui::click(&ui::element(&window, "Etiket"));
    settle();
    assert_eq!(window.get_log(), "alan1");
    assert_eq!(window.get_open(), "pencere");
}

#[test]
fn a_detail_is_a_panel_or_the_whole_screen() {
    let window = layers();
    window.invoke_show_panel();
    let bar = |window: &Layers| {
        settle();
        let close = ui::element(window, "Kapat");
        let title = ui::elements(window, "Görevler").pop().unwrap();
        (
            title.absolute_position().x,
            close.absolute_position().x + 40.0,
        )
    };
    ui::set_shape(&window, Shape::Wide);
    let width = window.window().size().width as f32;
    assert_eq!(bar(&window), (width - 540.0 + 24.0, width - 16.0));
    // Also when the window changes while it is open.
    ui::set_shape(&window, Shape::Narrow);
    let width = window.window().size().width as f32;
    assert_eq!(bar(&window), (24.0, width - 16.0));
    ui::click(&ui::element(&window, "Ayarlar"));
    assert_eq!(window.get_log(), "araç1");
}

fn inside(window: &Layers, element: &ElementHandle, what: &str) {
    let size = window.window().size().to_logical(1.0);
    let (corner, own) = (element.absolute_position(), element.size());
    assert!(
        corner.x >= 0.0
            && corner.y >= 0.0
            && corner.x + own.width <= size.width + 0.5
            && corner.y + own.height <= size.height + 0.5,
        "{what}: {corner:?} {own:?} in {size:?}"
    );
}

#[test]
fn nothing_goes_over_the_edge() {
    let window = layers();
    window.set_long(true);
    for (width, height) in [
        (1100.0, 720.0),
        (800.0, 360.0),
        (390.0, 844.0),
        (320.0, 480.0),
    ] {
        window.window().set_size(LogicalSize::new(width, height));
        settle();
        for (name, open) in ALL {
            open(&window);
            settle();
            let labels: &[&str] = match *name {
                "pencere" => &["Yeni görev", "Kapat", "Vazgeç", "Görev oluştur"],
                "alt sayfa" => &["Görünüm", "Kapat", "Takvim"],
                "onay" => &["Vazgeç", "Sütunu sil"],
                "panel" => &["Üyeler", "Kapat"],
                "çekmece" => &["Bugün", "Rutinler"],
                _ => &["Aç", "Çöpe at"],
            };
            for label in labels {
                let element = ui::elements(&window, label).pop();
                let element = element.unwrap_or_else(|| panic!("{label} in {name}"));
                inside(&window, &element, &format!("{label} in {name}"));
            }
            ui::press(&window, Key::Escape);
            settle();
        }
        // In the corner at the bottom right: above it and moved to the left.
        let last = ui::element(&window, "Son");
        ui::click(&last);
        settle();
        for label in ["Bir", "İki"] {
            inside(&window, &ui::element(&window, label), label);
        }
        let below = ui::element(&window, "İki").absolute_position().y;
        assert!(below < last.absolute_position().y);
        ui::press(&window, Key::Escape);
        settle();
    }
}

/// The buttons of a form stay above the keyboard of a phone, and clear of the edges it has.
#[test]
fn a_phone_covers_nothing() {
    let window = layers();
    ui::set_shape(&window, Shape::Narrow);
    window.set_inset(40.0);
    window.invoke_show_dialog();
    settle();
    let height = window.window().size().height as f32;
    let action = |window: &Layers| {
        let it = ui::element(window, "Görev oluştur");
        it.absolute_position().y + it.size().height
    };
    assert!(ui::element(&window, "Kapat").absolute_position().y >= 40.0);
    assert!((action(&window) - (height - 40.0 - 16.0)).abs() < 1.0);
    window.set_keyboard(300.0);
    settle();
    assert!((action(&window) - (height - 300.0 - 16.0)).abs() < 1.0);
    // Hidden as iOS does it: below the window, with its size.
    window.set_keyboard_top(height);
    settle();
    assert!((action(&window) - (height - 40.0 - 16.0)).abs() < 1.0);
    // At the side.
    window.set_keyboard_top(0.0);
    settle();
    assert!((action(&window) - (height - 40.0 - 16.0)).abs() < 1.0);
}

#[test]
fn less_motion_means_none() {
    let window = layers();
    let strength = || {
        let title = ui::elements(&window, "Yeni görev").pop().unwrap();
        title.computed_opacity()
    };
    window.invoke_show_dialog();
    assert!(strength() < 0.5, "it comes gradually");
    settle();
    assert!(strength() > 0.99);
    ui::press(&window, Key::Escape);
    ui::set_less_motion(true);
    window.invoke_show_dialog();
    assert!(strength() > 0.99, "it is there at once");
    ui::set_less_motion(false);
}

fn hint(window: &Layers) -> bool {
    // Only the hint has the shortcut.
    ElementHandle::find_by_element_id(window, "HintBubble::bubble")
        .any(|it| it.computed_opacity() > 0.0 && it.size().width > 24.0)
}

#[test]
fn a_hint_tells_the_name_of_an_icon() {
    let window = layers();
    let calendar = ui::element(&window, "Takvim");
    ui::hover(&window, &calendar);
    ui::advance(Duration::from_millis(350));
    assert!(!hint(&window));
    ui::advance(Duration::from_millis(100));
    assert!(hint(&window));
    ui::click(&calendar);
    settle();
    settle();
    assert!(!hint(&window), "the name is known after a press");

    // With the keyboard.
    let away = WindowEvent::PointerExited;
    window.window().dispatch_event(away);
    for _ in 0..4 {
        ui::press(&window, Key::Tab);
    }
    settle();
    ui::advance(Duration::from_millis(50));
    assert!(hint(&window));
    ui::press(&window, Key::Tab);
    ui::advance(Duration::from_millis(50));
    assert!(!hint(&window));
}

#[test]
fn a_finger_that_stays_reads_the_hint_and_presses_nothing() {
    let window = layers();
    window.global::<Touch<'_>>().set_finger(true);
    let calendar = ui::element(&window, "Takvim");
    let corner = calendar.absolute_position();
    let middle = LogicalPosition::new(corner.x + 20.0, corner.y + 20.0);
    ui::hold(&window, middle);
    ui::advance(Duration::from_millis(500));
    assert!(hint(&window));
    ui::release(&window, middle);
    assert_eq!(window.get_log(), "");
    ui::advance(Duration::from_millis(1600));
    ui::advance(Duration::from_millis(50));
    assert!(!hint(&window));
    ui::hold(&window, middle);
    ui::advance(Duration::from_millis(100));
    ui::release(&window, middle);
    assert_eq!(window.get_log(), "takvim", "a short press works again");
}

#[test]
fn a_field_has_a_menu_for_the_clipboard() {
    let window = layers();
    window.set_typed("sunum".into());
    let field = ui::element(&window, "Ad");
    let open = || {
        field.mock_single_click(PointerEventButton::Right);
        settle();
    };
    open();
    assert_eq!(
        ui::element(&window, "Kopyala").accessible_enabled(),
        Some(false)
    );
    ui::click(&ui::element(&window, "Tümünü seç"));
    settle();
    assert_eq!(window.get_focused(), "Ad");
    open();
    ui::click(&ui::element(&window, "Kes"));
    settle();
    assert_eq!(window.get_typed(), "");
    for _ in 0..2 {
        open();
        ui::click(&ui::element(&window, "Yapıştır"));
        settle();
    }
    assert_eq!(window.get_typed(), "sunumsunum");
}

fn toasts(window: &Layers) {
    let row = |id, tone, message: &str, action: &str| ToastRow {
        id,
        tone,
        message: message.into(),
        action: action.into(),
    };
    let rows = vec![
        row(1, ToastTone::Done, "Sunum taslağı tamamlandı", "Geri al"),
        row(2, ToastTone::Failed, "Kaydedilemedi", "Yeniden dene"),
        row(
            3,
            ToastTone::Info,
            "Bağlantı koptu. Yeniden bağlanınca devam edebilirsin.",
            "",
        ),
    ];
    let rows = Rc::new(VecModel::from(rows));
    window.global::<Toasts<'_>>().set_rows(ModelRc::from(rows));
    // Looking for them makes them; only then time passes for them.
    assert!(!ui::elements(window, "Geri al").is_empty());
    settle();
}

/// A toast can be used while a dialog is open; its action would otherwise be out of reach.
#[test]
fn toasts_are_above_a_dialog() {
    let window = layers();
    toasts(&window);
    let log = window.as_weak();
    window.global::<Toasts<'_>>().on_act(move |id| {
        log.unwrap().set_log(format!("geri al {id}").into());
    });
    window.invoke_show_dialog();
    ui::elements(&window, "Geri al");
    settle();
    // The window has one, the dialog the same one at the same place.
    let both = ui::elements(&window, "Geri al");
    assert_eq!(both.len(), 2);
    assert_eq!(both[0].absolute_position(), both[1].absolute_position());
    press_at(&window, middle(&both[0]));
    assert_eq!(window.get_log(), "geri al 1");
    assert_eq!(window.get_open(), "pencere");
}

#[test]
fn layers_look_as_agreed() {
    let window = layers();
    let mut pictures = Vec::new();
    let mut picture = |name: String| {
        settle();
        pictures.push((name, window.window().take_snapshot().expect("a picture")));
    };
    for look in [Look::Day, Look::Evening] {
        ui::set_look(look);
        for shape in [Shape::Wide, Shape::Narrow] {
            ui::set_shape(&window, shape);
            let name = |what: &str| format!("{what}-{look:?}-{shape:?}").to_lowercase();
            for (index, (_, open)) in ALL.iter().enumerate() {
                let what = ["dialog", "sheet", "confirm", "panel", "drawer", "menu"][index];
                open(&window);
                settle();
                if what == "menu" {
                    ui::press(&window, Key::DownArrow);
                }
                picture(name(what));
                ui::press(&window, Key::Escape);
                settle();
            }
            toasts(&window);
            ui::hover(&window, &ui::element(&window, "Takvim"));
            ui::advance(Duration::from_millis(50));
            picture(name("toasts"));
            window.window().dispatch_event(WindowEvent::PointerExited);
            window.global::<Toasts<'_>>().set_rows(ModelRc::default());
            settle();
        }
    }
    ui::set_look(Look::Day);
    ui::assert_pictures(CRATE, &pictures);
}

/// Every control is reached with Tab alone, in the order the page is read, and Shift+Tab goes the
/// same way back (T8.3.7, PRD `UX1`).
#[test]
fn the_keyboard_reaches_everything_in_reading_order() {
    let window = layers();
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
