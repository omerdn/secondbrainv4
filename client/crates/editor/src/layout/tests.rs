use unicode_segmentation::UnicodeSegmentation;

use super::*;
use crate::blocks::blocks;
use crate::document::Kind;
use crate::fixtures::{element, marked, page, text, typesetter};

const LONG: &str = "Bugün öğleden sonra çalışma odasında defterin ilk sayfasını yazdım; \
    yarın İstanbul'a gidip ağaçların altında bir süre dinleneceğim ve sonra eve döneceğim.";

#[test]
fn long_text_breaks_into_lines_within_the_width() {
    let mut typesetter = typesetter();
    let block = &page(&[LONG])[0];
    let wide = typesetter.lay(block, 2000.0);
    let narrow = typesetter.lay(block, 240.0);
    assert_eq!(wide.line_of(0), (0, 1));
    let (_, lines) = narrow.line_of(0);
    assert!(lines > 3, "{lines} lines");
    assert!(narrow.height > wide.height * 3.0);
    for piece in &narrow.pieces {
        assert!(piece.x + piece.width <= 240.5, "{piece:?}");
    }
    // Every letter is drawn exactly once.
    let drawn: String = narrow.pieces.iter().map(|p| p.text.as_str()).collect();
    assert_eq!(drawn.replace(' ', ""), LONG.replace(' ', ""));
}

#[test]
fn every_offset_hits_back_on_itself() {
    let mut typesetter = typesetter();
    let block = &page(&["ağaç İĞÜŞ öç e\u{301} son"])[0];
    let laid = typesetter.lay(block, 600.0);
    let mut last = -1.0;
    // "é" written as e and a combining accent is one place.
    let places = block.text.grapheme_indices(true).map(|(offset, _)| offset);
    for offset in places.chain([block.text.len()]) {
        let caret = laid.caret(offset);
        assert!(caret.x > last, "{offset}");
        last = caret.x;
        assert!(caret.height > 19.0);
        assert_eq!(
            laid.hit(caret.x + 0.5, caret.y + caret.height / 2.0),
            offset
        );
    }
}

#[test]
fn styles_choose_their_fonts() {
    let mut typesetter = typesetter();
    let root = vec![
        element(Kind::Heading, vec![text("Başlık")]),
        element(
            Kind::Paragraph,
            vec![
                text("düz "),
                marked("kalın", &["bold"]),
                marked(" kod", &["code"]),
            ],
        ),
        element(Kind::CodeBlock, vec![text("fn main() {}")]),
    ];
    let found = blocks(&root);
    let heading = typesetter.lay(&found[0], 600.0);
    assert_eq!(
        (heading.pieces[0].family, heading.pieces[0].weight),
        (HEADING_FONT, 600.0)
    );
    assert_eq!(heading.pieces[0].size, 28.0);
    let body = typesetter.lay(&found[1], 600.0);
    let looks: Vec<_> = body
        .pieces
        .iter()
        .map(|p| (p.text.trim(), p.family, p.weight))
        .collect();
    assert_eq!(
        looks,
        vec![
            ("düz", BODY_FONT, 400.0),
            ("kalın", BODY_FONT, 600.0),
            ("kod", CODE_FONT, 400.0)
        ]
    );
    let code = typesetter.lay(&found[2], 600.0);
    assert_eq!(code.pieces[0].family, CODE_FONT);
    assert_eq!((code.left, code.top), CODE_PADDING);
}

#[test]
fn an_empty_block_has_a_caret_and_a_line() {
    let mut typesetter = typesetter();
    let laid = typesetter.lay(&page(&[""])[0], 600.0);
    assert!(laid.pieces.is_empty() && laid.is_empty());
    let caret = laid.caret(0);
    assert!(caret.height > 19.0 && laid.height >= caret.height);
    assert_eq!(laid.hit(300.0, 10.0), 0);
}

#[test]
fn a_selection_has_one_box_per_line() {
    let mut typesetter = typesetter();
    let block = &page(&[LONG])[0];
    let laid = typesetter.lay(block, 240.0);
    let (_, lines) = laid.line_of(0);
    let boxes = laid.selection(0..block.text.len());
    assert_eq!(boxes.len(), lines);
    assert!(boxes.windows(2).all(|pair| pair[0].y < pair[1].y));
    assert!(laid.selection(3..3).is_empty());
}

#[test]
fn lists_and_quotes_move_the_text_in() {
    let mut typesetter = typesetter();
    let root = vec![element(
        Kind::Blockquote,
        vec![element(
            Kind::BulletList,
            vec![element(
                Kind::ListItem,
                vec![crate::fixtures::paragraph("madde")],
            )],
        )],
    )];
    let laid = typesetter.lay(&blocks(&root)[0], 600.0);
    assert_eq!(laid.left, LIST_INDENT + QUOTE_INDENT);
    assert!(laid.caret(0).x >= laid.left);
}
