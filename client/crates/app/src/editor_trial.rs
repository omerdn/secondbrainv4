//! A window with only the editor's page body (T8.6.2, T8.6.3), on a made-up page of about 10,000 words
//! with every kind of block. Only in debug builds: `cargo run -p client-app -- --editor`.

use client_core::i18n::Locale;
use client_editor::caret::Keys;
use client_editor::document::{Element, Kind, Node, Page, Run, Text, Value};
use client_editor::view::PageView;
use client_ui::gallery::EditorTrial;
use slint::ComponentHandle;

use crate::texts;

/// The platform's keyboard conventions.
#[must_use]
pub fn keys() -> Keys {
    if cfg!(any(target_os = "macos", target_os = "ios")) {
        Keys::Apple
    } else {
        Keys::Other
    }
}

/// Opens the window and runs until it is closed.
pub fn run() -> Result<(), slint::PlatformError> {
    let (window, _view) = window()?;
    window.run()
}

/// The window with the page in it, not shown yet.
pub fn window() -> Result<(EditorTrial, PageView<EditorTrial>), slint::PlatformError> {
    let window = EditorTrial::new()?;
    texts::connect(&window, Locale::default());
    let view = PageView::attach(&window, keys());
    let page = Page::new();
    page.append(&sample(10_000));
    view.open(page);
    Ok((window, view))
}

fn element(kind: Kind, children: Vec<Node>) -> Node {
    Node::Element(Element {
        children,
        ..Element::new(kind)
    })
}

fn text(runs: &[(&str, &[&str])]) -> Node {
    Node::Text(Text {
        runs: runs
            .iter()
            .map(|(value, marks)| {
                let mut run = Run::text(value);
                for mark in *marks {
                    run.marks
                        .insert((*mark).to_owned(), Value::Map(Default::default()));
                }
                run
            })
            .collect(),
        ..Text::default()
    })
}

fn paragraph(value: &str) -> Node {
    element(Kind::Paragraph, vec![text(&[(value, &[])])])
}

fn heading(level: i64, value: &str) -> Node {
    let mut heading = Element::new(Kind::Heading);
    heading
        .attributes
        .insert("level".to_owned(), Value::Number(level.into()));
    heading.children = vec![text(&[(value, &[])])];
    Node::Element(heading)
}

fn item(kind: Kind, value: &str, checked: Option<bool>) -> Node {
    let mut item = Element::new(kind);
    if let Some(checked) = checked {
        item.attributes
            .insert("checked".to_owned(), Value::Bool(checked));
    }
    item.children = vec![paragraph(value)];
    Node::Element(item)
}

/// A page of about `words` words: every kind of block first, then plain prose.
#[must_use]
pub fn sample(words: usize) -> Vec<Node> {
    let mut page = vec![
        heading(1, "Deneme sayfası"),
        element(
            Kind::Paragraph,
            vec![text(&[
                ("Bu sayfada ", &[]),
                ("kalın", &["bold"]),
                (", ", &[]),
                ("eğik", &["italic"]),
                (", ", &[]),
                ("altı çizili", &["underline"]),
                (", ", &[]),
                ("üstü çizili", &["strike"]),
                (", ", &[]),
                ("kod", &["code"]),
                (" ve ", &[]),
                ("bağlantı", &["link"]),
                (
                    " var. Emoji: 👍🏽 👨\u{200d}👩\u{200d}👧 🇹🇷; birleşik harf: e\u{301}; Türkçe: İıĞğŞşÇçÖöÜü.",
                    &[],
                ),
            ])],
        ),
        heading(2, "Listeler"),
        element(
            Kind::BulletList,
            vec![
                item(Kind::ListItem, "Birinci madde", None),
                item(
                    Kind::ListItem,
                    "İkinci madde, biraz daha uzun bir satır ki ekranın sonunda bir alt satıra geçsin ve imleç iki satır arasında gidip gelebilsin.",
                    None,
                ),
            ],
        ),
        element(
            Kind::OrderedList,
            vec![
                item(Kind::ListItem, "Sıralı bir", None),
                item(Kind::ListItem, "Sıralı iki", None),
            ],
        ),
        element(
            Kind::TaskList,
            vec![
                item(Kind::TaskItem, "Bitmiş iş", Some(true)),
                item(Kind::TaskItem, "Bekleyen iş", Some(false)),
            ],
        ),
        element(
            Kind::Blockquote,
            vec![
                paragraph("Alıntı içinde bir paragraf."),
                paragraph("Ve bir tane daha."),
            ],
        ),
        element(
            Kind::CodeBlock,
            vec![text(&[("fn main() {\n    println!(\"merhaba\");\n}", &[])])],
        ),
        element(Kind::Table, Vec::new()),
        heading(3, "Uzun metin"),
    ];
    const WORDS: [&str; 16] = [
        "defter",
        "ağaç",
        "günlük",
        "çalışma",
        "İstanbul",
        "şehir",
        "öğle",
        "yemeği",
        "ve",
        "sonra",
        "toplantı",
        "notları",
        "ışık",
        "gölge",
        "yağmur",
        "kahve",
    ];
    let mut count = 0;
    let mut paragraph_index = 0;
    while count < words {
        let length = 40 + (paragraph_index * 37) % 80;
        let line: Vec<&str> = (0..length)
            .map(|word| WORDS[(paragraph_index * 7 + word * 5 + word / 3) % WORDS.len()])
            .collect();
        page.push(paragraph(&line.join(" ")));
        count += length;
        paragraph_index += 1;
    }
    page
}
