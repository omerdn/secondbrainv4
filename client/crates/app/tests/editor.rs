//! The editor's page body in a window (T8.6.2): only the blocks in sight are drawn, and the
//! keyboard and the mouse move the caret and the selection.
#![cfg(debug_assertions)]
#![allow(clippy::expect_used, clippy::unwrap_used)]

use client_app::editor_trial;
use client_editor::caret::{Keys, Point, Selection};
use client_editor::clip::{Clip, Clipboard};
use client_editor::document::{Element, Kind, Node, Run, Text};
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
    // The page starts under the toolbar, after the page's top space.
    let toolbar = ui::element(window, "Biçim araçları");
    let top = toolbar.absolute_position().y + toolbar.size().height;
    let position = LogicalPosition::new(left + x, top + 32.0 + y);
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
    let (modifier, key) = match client_app::page::keys() {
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

    let toolbar = ui::element(&window, "Biçim araçları");
    let top = toolbar.absolute_position().y + toolbar.size().height;
    let position = |x: f32, y: f32| LogicalPosition::new(90.0 + x, top + 32.0 + y);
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

/// A window showing only `tree`.
fn window_with(tree: &[client_editor::document::Node]) -> (EditorTrial, PageView<EditorTrial>) {
    let (window, view) = window();
    let page = client_editor::document::Page::new();
    page.append(tree);
    view.open(page);
    (window, view)
}

/// `Y4`: a table's cells stand side by side with their borders; text wraps inside a cell, and a
/// long link breaks rather than run out of the page, on a wide and a narrow screen (T8.6.5).
#[test]
fn tables_look_as_agreed() {
    let (window, _view) = window_with(&editor_trial::tables());
    ui::assert_screenshots(&window, env!("CARGO_MANIFEST_DIR"), "editor-table");
}

/// `Y4`: Tab goes from cell to cell and typing replaces the cell's text; the arrows go down a
/// column and out of the table (T8.6.5).
#[test]
fn the_keyboard_walks_through_a_table() {
    let (window, view) = window_with(&editor_trial::tables());
    let texts = |view: &PageView<EditorTrial>| {
        view.with_blocks(|blocks| blocks.iter().map(|b| b.text.clone()).collect::<Vec<_>>())
    };
    assert_eq!(texts(&view)[1..4], ["Gün", "Konu", "Not"]);
    // Into the first cell, then Tab to the second: its text is selected and typing replaces it.
    click_at(&window, 2.0, 2.0);
    tap(&window, Key::DownArrow);
    assert_eq!(view.selection().focus.block, 1);
    tap(&window, Key::Tab);
    assert_eq!(
        view.selection(),
        Selection::new(Point::new(2, 0), Point::new(2, "Konu".len()))
    );
    type_text(&window, "Ders");
    assert_eq!(texts(&view)[2], "Ders");
    // Down the column: the cell below, then the one below it, then out of the table.
    tap(&window, Key::DownArrow);
    assert_eq!(view.selection().focus.block, 5);
    tap(&window, Key::DownArrow);
    assert_eq!(view.selection().focus.block, 8);
    tap(&window, Key::DownArrow);
    assert_eq!(
        texts(&view)[view.selection().focus.block],
        "Tablonun altındaki paragraf."
    );
}

fn tap(window: &EditorTrial, key: Key) {
    let window = window.window();
    window.dispatch_event(WindowEvent::KeyPressed { text: key.into() });
    window.dispatch_event(WindowEvent::KeyReleased { text: key.into() });
}

/// A clipboard of the test's own, so nothing reaches the system's.
#[derive(Default)]
struct TestClipboard(std::cell::RefCell<Clip>);

impl Clipboard for TestClipboard {
    fn read(&self) -> Clip {
        self.0.borrow().clone()
    }

    fn write(&self, clip: &Clip) {
        *self.0.borrow_mut() = clip.clone();
    }
}

fn paragraph(text: &str) -> Node {
    Node::Element(Element {
        children: vec![Node::Text(Text {
            runs: vec![Run::text(text)],
            ..Text::default()
        })],
        ..Element::new(Kind::Paragraph)
    })
}

fn texts(view: &PageView<EditorTrial>) -> Vec<String> {
    view.with_blocks(|blocks| blocks.iter().map(|b| b.text.clone()).collect())
}

/// `Y4`: the toolbar shows the format at the caret as selected, and its buttons change the
/// page while the page keeps the keyboard (T8.6.6).
#[test]
fn the_toolbar_shows_and_changes_the_format() {
    let (window, view) = window_with(&[paragraph("düz yazı burada")]);
    let model = window.global::<PageEditor<'_>>();
    click_at(&window, 2.0, 2.0);
    view.select(Selection::new(Point::new(0, 0), Point::new(0, "düz".len())));
    assert!(!model.get_format().bold);
    ui::click(&ui::element(&window, "Kalın"));
    assert!(model.get_format().bold);
    // Typing goes on in the page after a button.
    type_text(&window, "X");
    assert_eq!(texts(&view)[0], "X yazı burada");
    assert!(model.get_format().bold, "the typed text is bold too");
    ui::click(&ui::element(&window, "Başlık 1"));
    assert_eq!(model.get_format().heading, 1);
    ui::click(&ui::element(&window, "Yapılacaklar"));
    assert!(model.get_format().task_list);
    // The table's own actions show only in a table.
    assert!(ui::elements(&window, "Satır ekle").is_empty());
    ui::click(&ui::element(&window, "Tablo"));
    assert!(model.get_format().table);
    let before = texts(&view).len();
    ui::click(&ui::element(&window, "Satır ekle"));
    assert_eq!(texts(&view).len(), before + 3);
}

/// `Y4`: "/" lists the blocks, what follows it narrows the list, and Return makes the block in
/// place of what was typed; Esc closes the menu (T8.6.6).
#[test]
fn the_slash_menu_makes_blocks() {
    let (window, view) = window_with(&[paragraph("")]);
    let model = window.global::<PageEditor<'_>>();
    click_at(&window, 2.0, 2.0);
    type_text(&window, "/");
    assert!(model.get_slash().open);
    assert_eq!(model.get_slash().entries.row_count(), 8);
    type_text(&window, "alıntı");
    assert_eq!(model.get_slash().entries.row_count(), 1);
    tap(&window, Key::Return);
    assert!(!model.get_slash().open);
    assert!(model.get_format().quote);
    assert_eq!(texts(&view), [""]);
    // Esc closes it, and it stays closed while that "/" is there.
    type_text(&window, "/");
    assert!(model.get_slash().open);
    tap(&window, Key::Escape);
    assert!(!model.get_slash().open);
    type_text(&window, "k");
    assert!(!model.get_slash().open);
    assert_eq!(texts(&view), ["/k"]);
}

/// `Y4`: a press on an entry of the "/" menu chooses it (T8.6.6).
#[test]
fn a_press_chooses_from_the_slash_menu() {
    let (window, view) = window_with(&[paragraph("")]);
    click_at(&window, 2.0, 2.0);
    type_text(&window, "/kod");
    // The toolbar has a "Kod" too; the menu's is a list item.
    let entry = ui::elements(&window, "Kod")
        .into_iter()
        .find(|element| element.accessible_role() == Some(ui::AccessibleRole::ListItem))
        .unwrap();
    ui::click(&entry);
    assert!(window.global::<PageEditor<'_>>().get_format().code_block);
    assert_eq!(texts(&view), [""]);
}

/// `Y4`: copying gives text and HTML; pasting HTML keeps its formats and blocks, and an address
/// pasted over text makes it a link (T8.6.6).
#[test]
fn copy_and_paste_go_through_the_clipboard() {
    let (window, view) = window_with(&[paragraph("bir iki"), paragraph("")]);
    let clipboard = std::rc::Rc::new(TestClipboard::default());
    view.set_clipboard(clipboard.clone());
    click_at(&window, 2.0, 2.0);
    view.select(Selection::new(Point::new(0, 0), Point::new(0, "bir".len())));
    with_letter(&window, false, "c");
    assert_eq!(clipboard.read().text.as_deref(), Some("bir"));
    assert_eq!(clipboard.read().html.as_deref(), Some("<p>bir</p>"));
    with_letter(&window, false, "x");
    assert_eq!(texts(&view)[0], " iki");
    view.select(Selection::caret(Point::new(1, 0)));
    *clipboard.0.borrow_mut() = Clip {
        text: Some("Başlık madde".to_owned()),
        html: Some("<h2>Başlık</h2><ul><li><b>madde</b></li></ul><script>x</script>".to_owned()),
    };
    with_letter(&window, false, "v");
    assert_eq!(texts(&view), [" iki", "Başlık", "madde"]);
    assert!(window.global::<PageEditor<'_>>().get_format().bold);
    // Shift takes only the text.
    with_letter(&window, true, "v");
    assert_eq!(texts(&view)[2], "maddeBaşlık madde");
    // An address over selected text links it; the toolbar opens it.
    let opened = std::rc::Rc::new(std::cell::RefCell::new(Vec::<String>::new()));
    let seen = opened.clone();
    view.on_open_link(move |address| seen.borrow_mut().push(address.to_owned()));
    view.select(Selection::new(
        Point::new(0, 1),
        Point::new(0, " iki".len()),
    ));
    *clipboard.0.borrow_mut() = Clip {
        text: Some("https://routune.dev".to_owned()),
        html: None,
    };
    with_letter(&window, false, "v");
    assert_eq!(texts(&view)[0], " iki");
    view.select(Selection::caret(Point::new(0, 2)));
    let model = window.global::<PageEditor<'_>>();
    assert_eq!(model.get_format().link, "https://routune.dev");
    ui::click(&ui::element(&window, "Bağlantıyı aç"));
    assert_eq!(*opened.borrow(), ["https://routune.dev"]);
    ui::click(&ui::element(&window, "Bağlantıyı kaldır"));
    assert_eq!(model.get_format().link, "");
}

/// `Y4`: the toolbar with a table's actions, and the "/" menu open in a cell without the table
/// entry, on a wide and a narrow screen (T8.6.6).
#[test]
fn the_toolbar_and_the_slash_menu_look_as_agreed() {
    let (window, _view) = window_with(&editor_trial::tables());
    click_at(&window, 2.0, 2.0);
    tap(&window, Key::DownArrow);
    tap(&window, Key::Tab);
    type_text(&window, "/");
    let model = window.global::<PageEditor<'_>>();
    assert!(model.get_slash().open);
    assert_eq!(model.get_slash().entries.row_count(), 7);
    ui::assert_screenshots(&window, env!("CARGO_MANIFEST_DIR"), "editor-toolbar");
}

/// Cards from the test: a player's details, and a picture for every address.
#[derive(Default)]
struct TestCards {
    asked: std::cell::RefCell<Vec<String>>,
}

impl client_editor::cards::CardSource for TestCards {
    fn preview(
        &self,
        url: &str,
        done: client_editor::cards::Done<client_core::contracts::notebooks::Preview>,
    ) {
        self.asked.borrow_mut().push(url.to_owned());
        let preview = if url.contains("youtube") {
            client_core::contracts::notebooks::Preview::Embed {
                url: url.to_owned(),
                provider: client_core::contracts::notebooks::Provider::Youtube,
                embed_url: "https://www.youtube-nocookie.com/embed/abc".to_owned(),
                title: Some("Sabah rutini için sakin müzik".to_owned()),
                image: Some("https://i.ytimg.com/vi/abc/hqdefault.jpg".to_owned()),
            }
        } else {
            client_core::contracts::notebooks::Preview::Link {
                url: url.to_owned(),
                title: Some("Yeni kart".to_owned()),
                description: None,
                image: None,
                site_name: None,
            }
        };
        done(Some(preview));
    }

    fn picture(&self, url: &str, done: client_editor::cards::Done<client_core::pictures::Picture>) {
        // A gradient, warmer for a player's cover.
        let warm = url.contains("ytimg");
        let (width, height) = (160_u32, 90_u32);
        let mut rgba = Vec::with_capacity((width * height * 4) as usize);
        for y in 0..height {
            for x in 0..width {
                let (a, b) = ((x * 255 / width) as u8, (y * 255 / height) as u8);
                rgba.extend_from_slice(&if warm {
                    [200, a / 2 + 60, b / 3, 255]
                } else {
                    [b / 3 + 40, a / 2 + 80, 170, 255]
                });
            }
        }
        done(Some(client_core::pictures::Picture {
            width,
            height,
            rgba,
        }));
    }
}

/// `Y4`: a player and link previews are cards with cover, title and source, on a wide and a
/// narrow screen; nothing plays inside the app (T8.6.7).
#[test]
fn cards_look_as_agreed() {
    let (window, view) = window_with(&editor_trial::cards());
    let cards = std::rc::Rc::new(TestCards::default());
    view.set_cards(cards.clone());
    let model = window.global::<PageEditor<'_>>();
    let shown: Vec<_> = model
        .get_cards()
        .iter()
        .map(|card| {
            (
                card.title.to_string(),
                card.source.to_string(),
                card.has_picture,
            )
        })
        .collect();
    assert_eq!(
        shown[0],
        (
            "Sabah rutini için sakin müzik".to_owned(),
            "YouTube".to_owned(),
            true
        )
    );
    assert_eq!(
        shown[2],
        (
            "https://example.com/sayfa".to_owned(),
            "example.com".to_owned(),
            false
        )
    );
    // A player's details are asked once, whatever is drawn again.
    view.select(Selection::caret(Point::new(4, 0)));
    assert_eq!(
        *cards.asked.borrow(),
        ["https://www.youtube.com/watch?v=abc"]
    );
    ui::assert_screenshots(&window, env!("CARGO_MANIFEST_DIR"), "editor-cards");
}

/// `Y4`: a press on a card opens its link; the link field with nothing selected puts the
/// link's card after the caret (T8.6.7).
#[test]
fn cards_open_and_are_added_from_the_link_field() {
    let (window, view) = window_with(&editor_trial::cards());
    view.set_cards(std::rc::Rc::new(TestCards::default()));
    let opened = std::rc::Rc::new(std::cell::RefCell::new(Vec::<String>::new()));
    let seen = opened.clone();
    view.on_open_link(move |address| seen.borrow_mut().push(address.to_owned()));
    let card = ui::elements(
        &window,
        "Odaklanmak için uzun bir başlık: kartta iki satıra sığar, gerisi kısalır ve kart taşmaz · Routune Blog",
    );
    ui::click(&card[0]);
    assert_eq!(*opened.borrow(), ["https://routune.dev/yazi/odak"]);
    // The link field: the card goes in after the paragraph.
    let last = texts(&view).len() - 1;
    view.select(Selection::caret(Point::new(last, "Kartların".len())));
    let model = window.global::<PageEditor<'_>>();
    assert!(model.invoke_link("https://example.org/yeni".into()));
    let titles: Vec<_> = model
        .get_cards()
        .iter()
        .map(|card| card.title.to_string())
        .collect();
    assert!(titles.contains(&"Yeni kart".to_owned()), "{titles:?}");
    assert_eq!(texts(&view)[texts(&view).len() - 1], " altındaki paragraf.");
}

/// A phone-sized window used with a finger (`PageEditor.touch`), showing two paragraphs.
fn touch_window() -> (EditorTrial, PageView<EditorTrial>) {
    ui::start();
    let (window, view) = editor_trial::window().unwrap();
    window.global::<PageEditor<'_>>().set_touch(true);
    window.window().set_size(LogicalSize::new(390.0, 800.0));
    window.show().unwrap();
    let page = client_editor::document::Page::new();
    page.append(&[paragraph("Merhaba dünya"), paragraph("İkinci satır")]);
    view.open(page);
    (window, view)
}

/// A page point in the phone window: the column is 16px in, under the page's top space.
fn on_phone(x: f32, y: f32) -> LogicalPosition {
    LogicalPosition::new(16.0 + x, 32.0 + y)
}

fn finger_tap(window: &EditorTrial, position: LogicalPosition) {
    ui::hold(window, position);
    ui::release(window, position);
    ui::advance(std::time::Duration::from_millis(20));
}

fn long_press(window: &EditorTrial, position: LogicalPosition) {
    ui::hold(window, position);
    ui::advance(std::time::Duration::from_millis(500));
    ui::release(window, position);
    ui::advance(std::time::Duration::from_millis(20));
}

/// The middle of the first drawn piece whose text starts with `start`.
fn piece_at(window: &EditorTrial, start: &str) -> (f32, f32, f32) {
    let piece = window
        .global::<PageEditor<'_>>()
        .get_pieces()
        .iter()
        .find(|piece| piece.text.starts_with(start))
        .unwrap();
    (piece.x, piece.y + piece.height / 2.0, piece.width)
}

/// ADR-0035, `Y4`: on a phone a tap places the caret and brings the keyboard with the toolbar
/// on it; the keyboard writes through the hidden field, and a change the keyboard makes to a
/// whole word (autocorrect, a suggestion) replaces only that word (T8.6.8).
#[test]
fn a_finger_types_and_the_keyboard_corrects() {
    let (window, view) = touch_window();
    let (x, y, _) = piece_at(&window, "Merhaba");
    finger_tap(&window, on_phone(x + 1.0, y));
    assert_eq!(view.selection(), Selection::caret(Point::new(0, 0)));
    // The toolbar sits on the keyboard while the page has it.
    ui::element(&window, "Klavyeyi kapat");
    ui::element(&window, "Biçim araçları");

    type_text(&window, "Ah ");
    ui::advance(std::time::Duration::from_millis(20));
    assert_eq!(texts(&view)[0], "Ah Merhaba dünya");
    assert_eq!(view.selection(), Selection::caret(Point::new(0, 3)));

    // The keyboard rewrites the word before the caret.
    let field = ui::element(&window, "Sayfa metni");
    assert_eq!(field.accessible_value().unwrap(), "Ah Merhaba dünya");
    field.set_accessible_value("Ahh Merhaba dünya");
    ui::advance(std::time::Duration::from_millis(20));
    assert_eq!(texts(&view)[0], "Ahh Merhaba dünya");
    assert_eq!(texts(&view)[1], "İkinci satır");

    // A Turkish letter through the field stays whole.
    type_text(&window, "ğ");
    ui::advance(std::time::Duration::from_millis(20));
    assert!(texts(&view)[0].contains('ğ'), "{:?}", texts(&view));

    // Hiding the keyboard takes the toolbar with it.
    ui::click(&ui::element(&window, "Klavyeyi kapat"));
    ui::advance(std::time::Duration::from_millis(20));
    assert!(ui::elements(&window, "Klavyeyi kapat").is_empty());
}

/// ADR-0035, `Y4`: a long press selects the word and opens Cut/Copy/Paste; a handle moves one
/// end of the selection while a loupe shows the line; copy and paste go through the phone's
/// clipboard (T8.6.8).
#[test]
fn a_long_press_selects_and_the_menu_copies_and_pastes() {
    let (window, view) = touch_window();
    let model = window.global::<PageEditor<'_>>();
    let (x, y, _) = piece_at(&window, "Merhaba");
    long_press(&window, on_phone(x + 20.0, y));
    assert_eq!(
        view.selection(),
        Selection::new(Point::new(0, 0), Point::new(0, "Merhaba".len()))
    );
    assert!(model.get_ends().some);
    ui::element(&window, "Kopyala");
    ui::element(&window, "Kes");

    // The end handle, dragged to the end of the line.
    let end = model.get_ends().end;
    let grip = on_phone(end.x, end.y + end.height + 16.0);
    ui::hold(&window, grip);
    ui::advance(std::time::Duration::from_millis(20));
    assert!(
        ui::elements(&window, "Kopyala").is_empty(),
        "the menu waits"
    );
    let (_, line, width) = piece_at(&window, "Merhaba");
    window.window().dispatch_event(WindowEvent::PointerMoved {
        position: on_phone(x + width + 30.0, line + end.height + 16.0),
    });
    ui::advance(std::time::Duration::from_millis(20));
    ui::release(
        &window,
        on_phone(x + width + 30.0, line + end.height + 28.0),
    );
    ui::advance(std::time::Duration::from_millis(20));
    assert_eq!(
        view.selection(),
        Selection::new(Point::new(0, 0), Point::new(0, "Merhaba dünya".len()))
    );

    ui::click(&ui::element(&window, "Kopyala"));
    ui::advance(std::time::Duration::from_millis(20));
    // The second line's word, replaced by what was copied; the handles hang over its start.
    let (x, y, _) = piece_at(&window, "İkinci");
    long_press(&window, on_phone(x + 30.0, y));
    assert_eq!(view.selection().focus.block, 1);
    ui::click(&ui::element(&window, "Yapıştır"));
    ui::advance(std::time::Duration::from_millis(20));
    assert_eq!(texts(&view)[1], "Merhaba dünya satır");
}

/// `Y4`: the handles, the menu and the toolbar on the keyboard, as agreed (T8.6.8).
#[test]
fn touch_selection_looks_as_agreed() {
    let (window, _view) = touch_window();
    let (x, y, _) = piece_at(&window, "Merhaba");
    long_press(&window, on_phone(x + 20.0, y));
    ui::assert_screenshots(&window, env!("CARGO_MANIFEST_DIR"), "editor-touch");
}

/// What the screen reader is given of the page: each block's label, role and description.
fn read_out(window: &EditorTrial) -> Vec<(String, ui::AccessibleRole, String)> {
    let roles = [
        ui::AccessibleRole::Text,
        ui::AccessibleRole::ListItem,
        ui::AccessibleRole::Checkbox,
        ui::AccessibleRole::Button,
    ];
    let mut found: Vec<(String, String, ui::AccessibleRole, String)> =
        ui::ElementQuery::from_root(window)
            .match_descendants()
            .match_predicate(move |element| {
                element
                    .accessible_role()
                    .is_some_and(|role| roles.contains(&role))
                    && element
                        .type_name()
                        .is_some_and(|name| name.ends_with("Line"))
            })
            .find_all()
            .into_iter()
            .map(|element| {
                (
                    element.accessible_id().unwrap_or_default().to_string(),
                    element.accessible_label().unwrap_or_default().to_string(),
                    element.accessible_role().unwrap(),
                    element
                        .accessible_description()
                        .unwrap_or_default()
                        .to_string(),
                )
            })
            .collect();
    // The query's order is the tree's, which is what the screen reader follows.
    // One element can come as several handles, one for each component it is made of.
    let mut seen = std::collections::HashSet::new();
    found.retain(|line| seen.insert(line.0.clone()));
    found
        .drain(..)
        .map(|(_, label, role, description)| (label, role, description))
        .collect()
}

/// `UX1`: every block of the page, drawn or not, is one element for the screen reader with its
/// role, level or state, in the page's order (T8.6.12).
#[test]
fn every_block_reaches_the_screen_reader() {
    let (window, view) = window();
    let read = read_out(&window);
    let blocks = texts(&view);

    assert_eq!(read.len(), blocks.len());
    for ((label, _, _), text) in read.iter().zip(&blocks) {
        let expected = if text.is_empty() { "Boş satır" } else { text };
        assert_eq!(label, expected);
    }
    let find = |label: &str| {
        read.iter()
            .find(|(found, _, _)| found == label)
            .unwrap_or_else(|| panic!("no {label:?}"))
            .clone()
    };
    use ui::AccessibleRole as Role;
    assert_eq!(find("Deneme sayfası").1, Role::Text);
    assert_eq!(find("Deneme sayfası").2, "Başlık, düzey 1");
    assert_eq!(find("Birinci madde").1, Role::ListItem);
    assert_eq!(find("Birinci madde").2, "Liste öğesi");
    assert_eq!(find("Sıralı iki").2, "Liste öğesi 2");
    assert_eq!(find("Bitmiş iş").1, Role::Checkbox);
    assert_eq!(find("Ve bir tane daha.").2, "Alıntı");
    assert!(find("fn main() {\n    println!(\"merhaba\");\n}").2 == "Kod bloğu");
    assert!(
        read.iter()
            .any(|(_, _, description)| description == "Tablo hücresi, satır 2, sütun 1"),
        "{read:?}"
    );
    let ticked = |label: &str| {
        ui::elements(&window, label)
            .into_iter()
            .find(|element| element.accessible_role() == Some(Role::Checkbox))
            .and_then(|element| element.accessible_checked())
    };
    assert_eq!(ticked("Bitmiş iş"), Some(true));
    assert_eq!(ticked("Bekleyen iş"), Some(false));

    // The last block is far below and not drawn; it is there all the same.
    let last = blocks.last().unwrap().clone();
    assert!(
        !pieces(&window)
            .iter()
            .any(|(_, text)| last.starts_with(text.as_str()))
    );
    let id = format!("line-{}", blocks.len() - 1);
    let element = ui::ElementQuery::from_root(&window)
        .match_descendants()
        .match_predicate(move |element| element.accessible_id().is_some_and(|found| found == id))
        .find_first()
        .expect("the last block");
    assert_eq!(element.accessible_label().unwrap(), last.as_str());
    // Pressing it there puts the caret in it, and the page scrolls to it.
    element.invoke_accessible_default_action();
    assert_eq!(view.selection().focus, Point::new(blocks.len() - 1, 0));
    // Slint runs `changed` handlers on its next turn.
    ui::advance(std::time::Duration::from_millis(16));
    assert!(
        pieces(&window)
            .iter()
            .any(|(_, text)| last.starts_with(text.as_str()))
    );

    // Pressing a to-do item ticks it.
    let waiting = ui::elements(&window, "Bekleyen iş")
        .into_iter()
        .find(|element| element.accessible_role() == Some(Role::Checkbox))
        .unwrap();
    waiting.invoke_accessible_default_action();
    assert_eq!(ticked("Bekleyen iş"), Some(true));
}

/// `UX1`: a card is a button among the blocks; pressing it opens it (T8.6.12).
#[test]
fn a_card_is_read_as_a_button() {
    let (window, view) = window_with(&editor_trial::cards());
    let opened = std::rc::Rc::new(std::cell::RefCell::new(Vec::<String>::new()));
    let seen = opened.clone();
    view.on_open_link(move |address| seen.borrow_mut().push(address.to_owned()));
    let read = read_out(&window);
    let card = read
        .iter()
        .find(|(label, _, _)| label.ends_with("· Routune Blog"))
        .expect("the card");
    assert_eq!(card.1, ui::AccessibleRole::Button);
    assert_eq!(card.2, "Bağlantı kartı");
    ui::element(&window, &card.0).invoke_accessible_default_action();
    assert_eq!(*opened.borrow(), ["https://routune.dev/yazi/odak"]);
}
