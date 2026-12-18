//! The editor's page body in a window (T8.6.2): only the blocks in sight are drawn, and the
//! keyboard and the mouse move the caret and the selection.
#![cfg(debug_assertions)]
#![allow(clippy::expect_used, clippy::unwrap_used)]

use client_app::editor_trial;
use client_editor::caret::{Keys, Point, Selection};
use client_editor::view::PageView;
use client_testing::ui;
use client_ui::editor::PageEditor;
use client_ui::gallery::EditorTrial;
use slint::platform::{Key, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, LogicalSize, Model};

fn window() -> (EditorTrial, PageView<EditorTrial>) {
    ui::start();
    let (window, view) = editor_trial::window().unwrap();
    window.window().set_size(LogicalSize::new(900.0, 700.0));
    window.show().unwrap();
    (window, view)
}

fn pieces(window: &EditorTrial) -> Vec<(f32, String)> {
    window
        .global::<PageEditor<'_>>()
        .get_pieces()
        .iter()
        .map(|piece| (piece.y, piece.text.to_string()))
        .collect()
}

fn with_key(window: &EditorTrial, modifier: Key, key: Key) {
    let window = window.window();
    window.dispatch_event(WindowEvent::KeyPressed {
        text: modifier.into(),
    });
    window.dispatch_event(WindowEvent::KeyPressed { text: key.into() });
    window.dispatch_event(WindowEvent::KeyReleased { text: key.into() });
    window.dispatch_event(WindowEvent::KeyReleased {
        text: modifier.into(),
    });
}

/// Clicks a page point; the page column is centred and starts below a top space.
fn click_at(window: &EditorTrial, x: f32, y: f32) {
    let left = (900.0 - 720.0) / 2.0;
    let position = LogicalPosition::new(left + x, 32.0 + y);
    ui::hold(window, position);
    ui::release(window, position);
}

#[test]
fn only_the_blocks_in_sight_are_drawn() {
    let (window, _view) = window();
    let model = window.global::<PageEditor<'_>>();
    let height = model.get_page_height();
    assert!(height > 20_000.0, "a 10,000 word page: {height}");
    let drawn = pieces(&window);
    let lowest = drawn.iter().map(|(y, _)| *y).fold(0.0, f32::max);
    // The view and a screen's height around it, not the whole page.
    assert!(lowest < 2_200.0, "{lowest}");
    assert!(
        drawn
            .iter()
            .any(|(_, text)| text.contains("Deneme sayfası"))
    );
}

#[test]
fn keys_move_the_caret_and_bring_it_into_sight() {
    let (window, view) = window();
    let model = window.global::<PageEditor<'_>>();
    // The caret starts at the page's start; the title is focused by the window.
    ui::press(&window, Key::RightArrow);
    ui::press(&window, Key::RightArrow);
    assert_eq!(view.selection(), Selection::caret(Point::new(0, 2)));
    let caret = model.get_caret();
    assert!(caret.x > 0.0 && caret.height > 20.0);

    ui::press(&window, Key::DownArrow);
    assert_eq!(view.selection().focus.block, 1);

    // Shift extends.
    with_key(&window, Key::Shift, Key::RightArrow);
    let selection = view.selection();
    assert_eq!(selection.anchor.block, 1);
    assert_ne!(selection.anchor, selection.focus);
    assert!(model.get_selection().row_count() > 0);

    // The page's end, with the platform's own keys.
    let (modifier, key) = match editor_trial::keys() {
        Keys::Apple => (Key::Control, Key::DownArrow),
        Keys::Other => (Key::Control, Key::End),
    };
    let reveal = model.get_reveal();
    with_key(&window, modifier, key);
    let end = view.selection().focus;
    assert!(end.block > 100, "{end:?}");
    assert!(view.selection().is_collapsed());
    assert!(model.get_reveal() > reveal);
    // The view scrolled to it and the blocks there are drawn now.
    let caret_y = model.get_caret().y;
    let drawn = pieces(&window);
    assert!(
        drawn.iter().any(|(y, _)| (y - caret_y).abs() < 80.0),
        "{caret_y}"
    );
    assert!(drawn.iter().all(|(y, _)| *y > 15_000.0));
}

#[test]
fn the_mouse_places_the_caret_and_selects() {
    let (window, view) = window();
    let model = window.global::<PageEditor<'_>>();
    // The first line of the second block: the paragraph under the title.
    let first = model
        .get_pieces()
        .iter()
        .find(|piece| piece.text.starts_with("Bu sayfada"))
        .unwrap();
    click_at(&window, first.x + 3.0, first.y + first.height / 2.0);
    assert_eq!(view.selection(), Selection::caret(Point::new(1, 0)));

    let position = |x: f32, y: f32| LogicalPosition::new(90.0 + x, 32.0 + y);
    ui::hold(
        &window,
        position(first.x + 3.0, first.y + first.height / 2.0),
    );
    window.window().dispatch_event(WindowEvent::PointerMoved {
        position: position(first.x + 200.0, first.y + first.height / 2.0),
    });
    ui::release(
        &window,
        position(first.x + 200.0, first.y + first.height / 2.0),
    );
    let selection = view.selection();
    assert_eq!(selection.anchor, Point::new(1, 0));
    assert!(selection.focus.offset > 10, "{selection:?}");
    assert!(model.get_selection().row_count() > 0);
}

fn type_text(window: &EditorTrial, text: &str) {
    for letter in text.chars() {
        let text: slint::SharedString = letter.to_string().into();
        window
            .window()
            .dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
        window
            .window()
            .dispatch_event(WindowEvent::KeyReleased { text });
    }
}

/// Mod with a letter key: ⌘ on Apple systems, Ctrl elsewhere (Slint reports both as Control).
fn with_letter(window: &EditorTrial, shift: bool, letter: &str) {
    let window = window.window();
    window.dispatch_event(WindowEvent::KeyPressed {
        text: Key::Control.into(),
    });
    if shift {
        window.dispatch_event(WindowEvent::KeyPressed {
            text: Key::Shift.into(),
        });
    }
    window.dispatch_event(WindowEvent::KeyPressed {
        text: letter.into(),
    });
    window.dispatch_event(WindowEvent::KeyReleased {
        text: letter.into(),
    });
    if shift {
        window.dispatch_event(WindowEvent::KeyReleased {
            text: Key::Shift.into(),
        });
    }
    window.dispatch_event(WindowEvent::KeyReleased {
        text: Key::Control.into(),
    });
}

fn first_line(window: &EditorTrial) -> String {
    let mut drawn = pieces(window);
    drawn.sort_by(|a, b| a.0.total_cmp(&b.0));
    drawn
        .first()
        .map(|(_, text)| text.clone())
        .unwrap_or_default()
}

#[test]
fn typing_enter_and_undo_change_the_page() {
    let (window, view) = window();
    let title = first_line(&window);
    assert!(title.starts_with("Deneme sayfası"), "{title}");

    type_text(&window, "Yeni ");
    assert_eq!(first_line(&window), format!("Yeni {title}"));
    assert_eq!(view.selection(), Selection::caret(Point::new(0, 5)));

    ui::press(&window, Key::Return);
    assert_eq!(first_line(&window).trim_end(), "Yeni");
    assert_eq!(view.selection(), Selection::caret(Point::new(1, 0)));

    // Typing and Enter close together are one step or two, by the clock.
    for _ in 0..2 {
        if first_line(&window) != title {
            with_letter(&window, false, "z");
        }
    }
    assert_eq!(first_line(&window), title);
    assert_eq!(view.selection(), Selection::caret(Point::new(0, 0)));

    with_letter(&window, true, "z");
    let line = first_line(&window);
    assert!(line.starts_with("Yeni"), "{line:?}");
}
