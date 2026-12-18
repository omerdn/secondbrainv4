//! A window with only the editor's page body (T8.6.2, T8.6.3), on a made-up page of about 10,000 words
//! with every kind of block. Only in debug builds: `cargo run -p client-app -- --editor`.
//!
//! With a page's id, `--editor <id>`, the window edits that page on the server with others
//! (T8.6.4), as the person signed in to the app on this device, or the one whose session is in
//! `ROUTUNE_TRIAL_TOKEN`.

use std::rc::Rc;

use client_core::api::Api;
use client_core::contracts::access::{Explanation, Permission};
use client_core::contracts::identity::CurrentUser;
use client_core::i18n::Locale;
use client_core::session::{Session, Token};
use client_editor::caret::Keys;
use client_editor::collab::Me;
use client_editor::document::{Element, Kind, Node, Page, Run, Text, Value};
use client_editor::live::LivePage;
use client_editor::view::PageView;
use client_platform::session::TokenStore;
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

/// Opens the window on page `page` of the server, as the person signed in on this device, and runs
/// until it is closed.
pub fn run_live(page: uuid::Uuid) -> Result<(), slint::PlatformError> {
    let other = |error: &dyn std::fmt::Display| slint::PlatformError::Other(error.to_string());
    // Another account than the app's, for trying it as two people on one device.
    let token = match std::env::var("ROUTUNE_TRIAL_TOKEN") {
        Ok(token) => Token::new(token),
        Err(_) => TokenStore::default()
            .load()
            .map_err(|error| other(&error))?
            .ok_or_else(|| other(&"nobody is signed in on this device"))?,
    };
    let session = Session::new();
    session.sign_in(token);
    let api = Api::new(
        crate::account::server(),
        client_platform::current(),
        session,
    )
    .map_err(|error| other(&error))?;
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .map_err(|error| other(&error))?;
    let asking = api.clone();
    let (me, explanation) = runtime
        .block_on(async move {
            let explanation = format!("/access/items/{page}/explanation");
            tokio::try_join!(
                asking.get::<CurrentUser>("/me", &[]),
                asking.get::<Explanation>(&explanation, &[]),
            )
        })
        .map_err(|error| other(&error))?;
    let window = EditorTrial::new()?;
    texts::connect(&window, Locale::default());
    let view = PageView::attach(&window, keys());
    connect_system(&view);
    view.set_cards(std::rc::Rc::new(client_editor::cards::ServerCards::new(
        api.clone(),
        runtime.handle().clone(),
    )));
    let me = Me {
        id: me.id.to_string(),
        name: me.username,
    };
    let may_edit = explanation.permissions.contains(&Permission::Edit);
    let live = Rc::new(LivePage::open(
        &view,
        &api,
        runtime.handle(),
        page,
        me,
        may_edit,
    )?);
    live.on_state(|state| tracing::info!(to = ?state, "the page's channel"));
    window.run()?;
    drop(live);
    Ok(())
}

/// The window with the page in it, not shown yet.
pub fn window() -> Result<(EditorTrial, PageView<EditorTrial>), slint::PlatformError> {
    let window = EditorTrial::new()?;
    texts::connect(&window, Locale::default());
    let view = PageView::attach(&window, keys());
    connect_system(&view);
    let page = Page::new();
    page.append(&sample(10_000));
    view.open(page);
    Ok((window, view))
}

/// The system clipboard (`Y4`) and the browser for links in the page.
fn connect_system(view: &PageView<EditorTrial>) {
    view.set_clipboard(std::rc::Rc::new(SystemClipboard));
    view.on_open_link(|address| {
        client_platform::open_link(address);
    });
}

struct SystemClipboard;

impl client_editor::clip::Clipboard for SystemClipboard {
    fn read(&self) -> client_editor::clip::Clip {
        let contents = client_platform::clipboard::read();
        client_editor::clip::Clip {
            text: contents.text,
            html: contents.html,
        }
    }

    fn write(&self, clip: &client_editor::clip::Clip) {
        client_platform::clipboard::write(
            clip.text.as_deref().unwrap_or_default(),
            clip.html.as_deref(),
        );
    }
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

/// A heading, a player, a link card with a long title and one without a picture (`Y4`, T8.6.7).
#[must_use]
pub fn cards() -> Vec<Node> {
    let node = |kind: Kind, attributes: &[(&str, &str)]| {
        let mut element = Element::new(kind);
        for (name, value) in attributes {
            element
                .attributes
                .insert((*name).to_owned(), Value::from(*value));
        }
        Node::Element(element)
    };
    vec![
        heading(2, "Bağlantılar"),
        node(
            Kind::Embed,
            &[
                ("src", "https://www.youtube-nocookie.com/embed/abc"),
                ("provider", "youtube"),
                ("url", "https://www.youtube.com/watch?v=abc"),
            ],
        ),
        node(
            Kind::LinkPreview,
            &[
                ("url", "https://routune.dev/yazi/odak"),
                (
                    "title",
                    "Odaklanmak için uzun bir başlık: kartta iki satıra sığar, gerisi kısalır ve kart taşmaz",
                ),
                ("description", "Günlük düzen üzerine kısa bir yazı."),
                ("site", "Routune Blog"),
                ("image", "https://routune.dev/kapak.png"),
            ],
        ),
        node(Kind::LinkPreview, &[("url", "https://example.com/sayfa")]),
        paragraph("Kartların altındaki paragraf."),
    ]
}

/// A heading, a table with a header row and a paragraph (`Y4`): one cell's text wraps over
/// several lines and another holds a link longer than its cell.
#[must_use]
pub fn tables() -> Vec<Node> {
    vec![
        heading(2, "Haftalık tablo"),
        table(&[
            &["Gün", "Konu", "Not"],
            &[
                "Pazartesi",
                "Okuma",
                "Bir hücrenin metni uzadıkça satır kayar ve tablo sayfanın dışına taşmaz.",
            ],
            &[
                "Salı",
                "Yazma",
                "https://example.com/cok/uzun/bir/baglanti/adresi/hucreye/sigmaz",
            ],
        ]),
        paragraph("Tablonun altındaki paragraf."),
    ]
}

/// A table whose first row is its header row.
fn table(rows: &[&[&str]]) -> Node {
    let rows = rows
        .iter()
        .enumerate()
        .map(|(index, cells)| {
            let kind = if index == 0 {
                Kind::TableHeader
            } else {
                Kind::TableCell
            };
            let cells = cells
                .iter()
                .map(|value| element(kind.clone(), vec![paragraph(value)]))
                .collect();
            element(Kind::TableRow, cells)
        })
        .collect();
    element(Kind::Table, rows)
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
        tables().remove(1),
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
