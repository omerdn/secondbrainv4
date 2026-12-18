//! Times typing into a 10,000 word page (T8.6.2): per key, the document change, reading the page
//! again, measuring what changed, and the caret and the blocks in sight. Run it in release:
//! `cargo run --release -p client-editor --example typing`.
#![allow(clippy::print_stdout, clippy::expect_used, clippy::unwrap_used)]

use std::time::Instant;

use client_editor::blocks::blocks;
use client_editor::document::{Element, Kind, Node, PAGE_FIELD, Page, Run, Text};
use client_editor::layout::Typesetter;
use client_editor::sheet::Sheet;
use yrs::{GetString, Text as _, Transact, XmlFragment, XmlOut};

const FONTS: [&[u8]; 4] = [
    include_bytes!("../../ui/fonts/Newsreader-Regular.ttf"),
    include_bytes!("../../ui/fonts/Newsreader-SemiBold.ttf"),
    include_bytes!("../../ui/fonts/BricolageGrotesque-SemiBold.ttf"),
    include_bytes!("../../ui/fonts/JetBrainsMono-Regular.ttf"),
];

fn paragraph(text: &str) -> Node {
    Node::Element(Element {
        children: vec![Node::Text(Text {
            runs: vec![Run::text(text)],
            ..Text::default()
        })],
        ..Element::new(Kind::Paragraph)
    })
}

fn main() {
    const WORDS: [&str; 8] = [
        "defter",
        "ağaç",
        "günlük",
        "çalışma",
        "İstanbul",
        "şehir",
        "öğle",
        "notları",
    ];
    let nodes: Vec<Node> = (0..125)
        .map(|p| {
            paragraph(
                &(0..80)
                    .map(|w| WORDS[(p + w * 3) % 8])
                    .collect::<Vec<_>>()
                    .join(" "),
            )
        })
        .collect();
    let page = Page::new();
    page.append(&nodes);
    let mut sheet = Sheet::new(Typesetter::with_fonts(&FONTS), 720.0);
    let started = Instant::now();
    sheet.set_blocks(blocks(&page.read()));
    println!(
        "first layout of {} blocks: {:.1} ms",
        sheet.len(),
        started.elapsed().as_secs_f64() * 1e3
    );

    let root = page.doc().get_or_insert_xml_fragment(PAGE_FIELD);
    let mut times = Vec::new();
    for letter in "Bugün öğleden sonra yazdım; yarın da yazacağım. "
        .chars()
        .cycle()
        .take(400)
    {
        let started = Instant::now();
        {
            let mut txn = page.doc().transact_mut();
            let Some(XmlOut::Element(paragraph)) = root.get(&txn, 60) else {
                panic!()
            };
            let Some(XmlOut::Text(text)) = paragraph.get(&txn, 0) else {
                panic!()
            };
            let end = text.get_string(&txn).encode_utf16().count() as u32;
            text.insert(&mut txn, end, letter.encode_utf8(&mut [0; 4]));
        }
        sheet.set_blocks(blocks(&page.read()));
        let top = sheet.top(60);
        let shown = sheet.visible(top - 300.0, 800.0);
        let laid = sheet.laid(60);
        let caret = laid.caret(laid.len());
        assert!(shown.contains(&60) && caret.height > 0.0);
        times.push(started.elapsed().as_secs_f64() * 1e3);
    }
    times.sort_by(f64::total_cmp);
    println!(
        "per key over {} keys: median {:.2} ms, 95th {:.2} ms, worst {:.2} ms",
        times.len(),
        times[times.len() / 2],
        times[times.len() * 95 / 100],
        times[times.len() - 1]
    );
}
