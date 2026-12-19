//! Pages and fonts for the tests.

use proptest::prelude::*;

use crate::blocks::{Block, blocks};
use crate::document::{Element, Kind, MarkKind, Node, Run, Text, Value};
use crate::layout::Typesetter;
use crate::sheet::Sheet;

/// The embedded fonts the editor writes in, as the app registers them.
pub(crate) const FONTS: [&[u8]; 8] = [
    include_bytes!("../../ui/fonts/Newsreader-Regular.ttf"),
    include_bytes!("../../ui/fonts/Newsreader-Italic.ttf"),
    include_bytes!("../../ui/fonts/Newsreader-SemiBold.ttf"),
    include_bytes!("../../ui/fonts/Newsreader-SemiBoldItalic.ttf"),
    include_bytes!("../../ui/fonts/BricolageGrotesque-SemiBold.ttf"),
    include_bytes!("../../ui/fonts/BricolageGrotesque-Bold.ttf"),
    include_bytes!("../../ui/fonts/JetBrainsMono-Regular.ttf"),
    include_bytes!("../../ui/fonts/JetBrainsMono-Bold.ttf"),
];

pub(crate) fn typesetter() -> Typesetter {
    Typesetter::with_fonts(&FONTS)
}

pub(crate) fn element(kind: Kind, children: Vec<Node>) -> Node {
    Node::Element(Element {
        children,
        ..Element::new(kind)
    })
}

pub(crate) fn with(kind: Kind, attribute: &str, value: Value, children: Vec<Node>) -> Node {
    let mut element = Element::new(kind);
    element.attributes.insert(attribute.to_owned(), value);
    element.children = children;
    Node::Element(element)
}

pub(crate) fn text(value: &str) -> Node {
    Node::Text(Text {
        runs: vec![Run::text(value)],
        ..Text::default()
    })
}

pub(crate) fn marked(value: &str, marks: &[&str]) -> Node {
    let mut run = Run::text(value);
    for mark in marks {
        run.marks
            .insert((*mark).to_owned(), crate::tree::plain_mark());
    }
    Node::Text(Text {
        runs: vec![run],
        ..Text::default()
    })
}

pub(crate) fn paragraph(value: &str) -> Node {
    element(Kind::Paragraph, vec![text(value)])
}

/// Paragraphs of the given texts.
pub(crate) fn page(paragraphs: &[&str]) -> Vec<Block> {
    blocks(&paragraphs.iter().map(|p| paragraph(p)).collect::<Vec<_>>())
}

pub(crate) fn sheet(paragraphs: &[&str], width: f32) -> Sheet {
    let mut sheet = Sheet::new(typesetter(), width);
    sheet.set_blocks(page(paragraphs));
    sheet
}

/// About `words` words of ordinary prose, in paragraphs of 80.
pub(crate) fn long_page(words: usize) -> Vec<Node> {
    const WORDS: [&str; 12] = [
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
    ];
    (0..words.div_ceil(80))
        .map(|p| {
            let line: Vec<&str> = (0..80)
                .map(|w| WORDS[(p * 7 + w * 5) % WORDS.len()])
                .collect();
            paragraph(&line.join(" "))
        })
        .collect()
}

// Trees written short, and an editing session that checks every change.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::caret::{Point, Selection};
use crate::commands::Command;
use crate::document::{Insert, Page};
use crate::editor::{Editor, Outcome};

pub(crate) fn p(value: &str) -> Node {
    if value.is_empty() {
        return element(Kind::Paragraph, Vec::new());
    }
    paragraph(value)
}

pub(crate) fn h(level: i64, value: &str) -> Node {
    let children = if value.is_empty() {
        Vec::new()
    } else {
        vec![text(value)]
    };
    with(
        Kind::Heading,
        "level",
        Value::Number(level.into()),
        children,
    )
}

pub(crate) fn code(value: &str) -> Node {
    let children = if value.is_empty() {
        Vec::new()
    } else {
        vec![text(value)]
    };
    element(Kind::CodeBlock, children)
}

pub(crate) fn ul(items: Vec<Node>) -> Node {
    element(Kind::BulletList, items)
}

pub(crate) fn ol(items: Vec<Node>) -> Node {
    with(Kind::OrderedList, "start", Value::Number(1.into()), items)
}

pub(crate) fn tl(items: Vec<Node>) -> Node {
    element(Kind::TaskList, items)
}

pub(crate) fn li(children: Vec<Node>) -> Node {
    element(Kind::ListItem, children)
}

pub(crate) fn ti(checked: bool, children: Vec<Node>) -> Node {
    with(Kind::TaskItem, "checked", Value::Bool(checked), children)
}

pub(crate) fn q(children: Vec<Node>) -> Node {
    element(Kind::Blockquote, children)
}

pub(crate) fn hr() -> Node {
    element(Kind::HorizontalRule, Vec::new())
}

/// A page with the common blocks, nested lists among them. Made up: no one's page.
pub(crate) fn sample() -> Vec<Node> {
    vec![
        h(1, "Başlık"),
        p("bir iki"),
        ul(vec![
            li(vec![p("madde"), ul(vec![li(vec![p("iç")])])]),
            li(vec![p("ikinci")]),
        ]),
        tl(vec![ti(true, vec![p("iş")])]),
        q(vec![p("alıntı"), p("")]),
        code("kod\nsatır"),
        p("son"),
    ]
}

/// Made-up pages of every common block with short words (`T8.6.11`): tests never use live data.
pub(crate) fn pages() -> impl Strategy<Value = Vec<Node>> {
    let words = || prop::sample::select(vec!["", "bir", "iki üç", "çiçek", "Ödev 3", "ağaç"]);
    let block = prop_oneof![
        3 => words().prop_map(p),
        1 => (1i64..=3, words()).prop_map(|(level, value)| h(level, value)),
        1 => words().prop_map(|value| ul(vec![li(vec![p(value)])])),
        1 => words().prop_map(|value| ol(vec![li(vec![p(value)]), li(vec![p("son")])])),
        1 => (any::<bool>(), words()).prop_map(|(done, value)| tl(vec![ti(done, vec![p(value)])])),
        1 => words().prop_map(|value| q(vec![p(value)])),
        1 => words().prop_map(code),
        1 => Just(hr()),
    ];
    prop::collection::vec(block, 1..7)
}

/// What keys and the toolbar do to a page.
pub(crate) fn commands() -> impl Strategy<Value = Command> {
    prop_oneof![
        prop::sample::select(vec!["a", " ", "#", "-", "*", "`", ">", "1", ".", "ğ"])
            .prop_map(|text| Command::Insert(text.to_owned())),
        any::<bool>().prop_map(|forward| Command::Delete { forward, to: None }),
        Just(Command::Enter),
        Just(Command::HardBreak),
        Just(Command::Indent),
        Just(Command::Outdent),
        Just(Command::Mark(MarkKind::Bold)),
        Just(Command::Mark(MarkKind::Code)),
        Just(Command::Paragraph),
        (1u8..=3).prop_map(Command::Heading),
        Just(Command::Code),
        prop::sample::select(vec![Kind::BulletList, Kind::OrderedList, Kind::TaskList])
            .prop_map(Command::List),
        Just(Command::Quote),
        (0usize..12).prop_map(Command::Task),
    ]
}

/// Puts the selection where a generated step says, inside the page as it is now.
pub(crate) fn aim(session: &mut Session, block: usize, offset: usize, length: usize) {
    if session.blocks.is_empty() {
        return;
    }
    let block = block % session.blocks.len();
    let text = &session.blocks[block].text;
    let offset = text.floor_char_boundary(offset.min(text.len()));
    let end = text.floor_char_boundary((offset + length).min(text.len()));
    if session.blocks[block].is_text() {
        if length.is_multiple_of(3) {
            session.select((block, offset), (block, end));
        } else {
            session.caret(block, offset);
        }
    }
}

pub(crate) fn table(rows: Vec<Node>) -> Node {
    element(Kind::Table, rows)
}

pub(crate) fn tr(cells: Vec<Node>) -> Node {
    element(Kind::TableRow, cells)
}

pub(crate) fn th(children: Vec<Node>) -> Node {
    element(Kind::TableHeader, children)
}

pub(crate) fn td(children: Vec<Node>) -> Node {
    element(Kind::TableCell, children)
}

/// A tree written short: `p"text"`, `h2"…"`, `code"…"`, `ul[…]`, `ol[…]`, `tl[…]`, `li[…]`,
/// `ti[…]` (`ti+[…]` ticked), `q[…]`, `hr`; marked text as `<bold,italic:text>`, a line break
/// as `⏎`. Other attributes are left out.
pub(crate) fn show(tree: &[Node]) -> String {
    tree.iter().map(show_node).collect::<Vec<_>>().join(" ")
}

fn show_inline(children: &[Node]) -> String {
    let mut out = String::new();
    for node in children {
        match node {
            Node::Text(text) => {
                for run in &text.runs {
                    let value = match &run.insert {
                        Insert::Text(value) => value.clone(),
                        Insert::Embed(_) => "￼".to_owned(),
                    };
                    if run.marks.is_empty() {
                        out.push_str(&value);
                    } else {
                        let names: Vec<_> = run.marks.keys().map(String::as_str).collect();
                        out.push_str(&format!("<{}:{value}>", names.join(",")));
                    }
                }
            }
            Node::Element(element) if element.kind == Kind::HardBreak => out.push('⏎'),
            Node::Element(element) => out.push_str(&format!("[{}]", element.kind.tag())),
        }
    }
    out
}

fn show_node(node: &Node) -> String {
    let Node::Element(element) = node else {
        return "text?".to_owned();
    };
    let inner = || show(&element.children);
    match element.kind {
        Kind::Paragraph => format!("p\"{}\"", show_inline(&element.children)),
        Kind::Heading => format!("h{}\"{}\"", element.level(), show_inline(&element.children)),
        Kind::CodeBlock => format!("code\"{}\"", show_inline(&element.children)),
        Kind::BulletList => format!("ul[{}]", inner()),
        Kind::OrderedList => format!("ol[{}]", inner()),
        Kind::TaskList => format!("tl[{}]", inner()),
        Kind::ListItem => format!("li[{}]", inner()),
        Kind::TaskItem if element.checked() => format!("ti+[{}]", inner()),
        Kind::TaskItem => format!("ti[{}]", inner()),
        Kind::Blockquote => format!("q[{}]", inner()),
        Kind::HorizontalRule => "hr".to_owned(),
        Kind::Table => format!("table[{}]", inner()),
        Kind::TableRow => format!("tr[{}]", inner()),
        Kind::TableHeader => format!("th[{}]", inner()),
        Kind::TableCell => format!("td[{}]", inner()),
        _ => format!("{}[{}]", element.kind.tag(), inner()),
    }
}

/// Where the tree breaks the web editor's schema, which would drop what it cannot read.
pub(crate) fn schema_errors(tree: &[Node]) -> Vec<String> {
    let mut errors = Vec::new();
    if tree.is_empty() {
        errors.push("an empty page".to_owned());
    }
    for node in tree {
        check(node, &mut errors);
    }
    errors
}

fn check(node: &Node, errors: &mut Vec<String>) {
    let Node::Element(element) = node else {
        errors.push("text among blocks".to_owned());
        return;
    };
    let kinds: Vec<&Kind> = element
        .children
        .iter()
        .filter_map(|child| match child {
            Node::Element(child) => Some(&child.kind),
            Node::Text(_) => None,
        })
        .collect();
    let here = show_node(node);
    match element.kind {
        Kind::BulletList | Kind::OrderedList | Kind::TaskList => {
            let item = crate::tree::item_of(&element.kind);
            if element.children.is_empty() || kinds.iter().any(|kind| **kind != item) {
                errors.push(format!("a list with other than its items: {here}"));
            }
        }
        Kind::ListItem | Kind::TaskItem => {
            if kinds.first() != Some(&&Kind::Paragraph) {
                errors.push(format!("an item not starting with a paragraph: {here}"));
            }
        }
        Kind::Table | Kind::TableRow | Kind::TableHeader | Kind::TableCell => {
            let inner = match element.kind {
                Kind::Table => vec![Kind::TableRow],
                Kind::TableRow => vec![Kind::TableHeader, Kind::TableCell],
                _ => Vec::new(),
            };
            if element.children.is_empty() {
                errors.push(format!("an empty table part: {here}"));
            }
            if !inner.is_empty() && kinds.iter().any(|kind| !inner.contains(kind)) {
                errors.push(format!("a table part with other children: {here}"));
            }
            if inner.is_empty() && has_table(&element.children) {
                errors.push(format!("a table inside a table: {here}"));
            }
            if inner.is_empty()
                && kinds.iter().any(|kind| {
                    matches!(kind, Kind::TableRow | Kind::TableHeader | Kind::TableCell)
                })
            {
                errors.push(format!("a cell holding table parts: {here}"));
            }
        }
        Kind::Blockquote if element.children.is_empty() => {
            errors.push(format!("an empty quote: {here}"));
        }
        Kind::CodeBlock => {
            let plain = element.children.iter().all(|child| match child {
                Node::Text(text) => text.runs.iter().all(|run| run.marks.is_empty()),
                Node::Element(_) => false,
            });
            if !plain {
                errors.push(format!("a code block with more than text: {here}"));
            }
        }
        _ => {}
    }
    if !crate::tree::is_textblock(&element.kind) {
        for child in &element.children {
            check(child, errors);
        }
    }
}

fn has_table(children: &[Node]) -> bool {
    children.iter().any(|child| match child {
        Node::Element(element) => element.kind == Kind::Table || has_table(&element.children),
        Node::Text(_) => false,
    })
}

/// An editor on a page, with its blocks and selection, and a clock the test moves.
pub(crate) struct Session {
    pub editor: Editor,
    pub blocks: Vec<Block>,
    pub selection: Selection,
    clock: Arc<AtomicU64>,
}

impl Session {
    pub(crate) fn new(tree: Vec<Node>) -> Self {
        let page = Page::new();
        page.append(&tree);
        Self::open(page)
    }

    pub(crate) fn open(page: Page) -> Self {
        let clock = Arc::new(AtomicU64::new(1_000));
        let time = clock.clone();
        let editor = Editor::with_clock(page, Arc::new(move || time.load(Ordering::SeqCst)));
        let blocks = editor.blocks();
        Self {
            editor,
            blocks,
            selection: Selection::default(),
            clock,
        }
    }

    /// Lets time pass, so the next change is an undo step of its own.
    pub(crate) fn later(&self) {
        self.clock.fetch_add(1_000, Ordering::SeqCst);
    }

    pub(crate) fn caret(&mut self, block: usize, offset: usize) -> &mut Self {
        self.selection = Selection::caret(Point::new(block, offset));
        self.editor.moved();
        self
    }

    pub(crate) fn select(&mut self, from: (usize, usize), to: (usize, usize)) -> &mut Self {
        self.selection = Selection::new(Point::new(from.0, from.1), Point::new(to.0, to.1));
        self.editor.moved();
        self
    }

    /// The caret at the end of the block that holds `text`.
    pub(crate) fn after(&mut self, text: &str) -> &mut Self {
        let index = self
            .blocks
            .iter()
            .position(|block| block.text == text)
            .unwrap_or_else(|| panic!("no block {text:?} in {}", self.show()));
        self.caret(index, text.len())
    }

    /// Runs a command; the page keeps to the schema. `false` when it was not for the page.
    pub(crate) fn run(&mut self, command: Command) -> bool {
        let outcome = self.editor.run(&self.blocks, self.selection, command);
        let taken = outcome != Outcome::Pass;
        match outcome {
            Outcome::Changed { blocks, selection } => {
                self.blocks = blocks;
                self.selection = selection;
            }
            Outcome::Selected(selection) => self.selection = selection,
            Outcome::Pass | Outcome::Stay => {}
        }
        let errors = schema_errors(self.editor.tree());
        assert!(errors.is_empty(), "{errors:?} in {}", self.show());
        taken
    }

    /// Types every character on its own, as keys do.
    pub(crate) fn typing(&mut self, text: &str) -> &mut Self {
        for character in text.chars() {
            self.run(Command::Insert(character.to_string()));
        }
        self
    }

    pub(crate) fn backspace(&mut self) -> &mut Self {
        self.delete(false)
    }

    pub(crate) fn delete(&mut self, forward: bool) -> &mut Self {
        use unicode_segmentation::UnicodeSegmentation;
        let focus = self.selection.focus;
        let text = &self.blocks[focus.block].text;
        let to = if !self.selection.is_collapsed() {
            None
        } else if forward {
            text[focus.offset..]
                .graphemes(true)
                .next()
                .map(|g| focus.offset + g.len())
        } else {
            text[..focus.offset]
                .grapheme_indices(true)
                .next_back()
                .map(|(i, _)| i)
        };
        self.run(Command::Delete { forward, to });
        self
    }

    pub(crate) fn press(&mut self, command: Command) -> &mut Self {
        self.run(command);
        self
    }

    pub(crate) fn show(&self) -> String {
        show(self.editor.tree())
    }

    /// The caret's block text and offset.
    pub(crate) fn at(&self) -> (String, usize) {
        let focus = self.selection.focus;
        (self.blocks[focus.block].text.clone(), focus.offset)
    }
}
