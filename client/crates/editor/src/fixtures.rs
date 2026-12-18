//! Pages and fonts for the tests.

use crate::blocks::{Block, blocks};
use crate::document::{Element, Kind, Node, Run, Text, Value};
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
        run.marks.insert((*mark).to_owned(), Value::Null);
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
