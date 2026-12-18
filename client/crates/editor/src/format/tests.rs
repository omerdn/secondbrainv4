//! `Y4`: the toolbar shows the format at the caret as selected.

use super::*;
use crate::commands::Command;
use crate::document::{Element, Node};
use crate::fixtures::{Session, code, h, li, marked, ol, p, q, table, td, tr, ul, with};

#[test]
fn the_caret_shows_its_texts_formats() {
    let mut session = Session::new(vec![Node::Element(Element {
        children: vec![
            marked("kalın", &["bold"]),
            marked("ikisi", &["bold", "italic"]),
        ],
        ..Element::new(Kind::Paragraph)
    })]);
    session.caret(0, 2);
    let format = session.editor.format(&session.blocks, session.selection);
    assert!(format.bold && !format.italic);
    session.caret(0, "kalınik".len());
    let format = session.editor.format(&session.blocks, session.selection);
    assert!(format.bold && format.italic);
    // A selection shows a format only when all of it has it.
    session.select((0, 2), (0, "kalınik".len()));
    let format = session.editor.format(&session.blocks, session.selection);
    assert!(format.bold && !format.italic);
}

#[test]
fn a_format_switched_for_the_next_text_shows_at_once() {
    let mut session = Session::new(vec![p("düz")]);
    session.caret(0, "düz".len());
    session.run(Command::Mark(MarkKind::Italic));
    let format = session.editor.format(&session.blocks, session.selection);
    assert!(format.italic);
}

#[test]
fn the_block_and_what_holds_it_show() {
    let session = Session::new(vec![
        h(2, "başlık"),
        ul(vec![li(vec![p("madde"), ol(vec![li(vec![p("iç")])])])]),
        q(vec![p("söz")]),
        code("kod"),
        table(vec![tr(vec![td(vec![p("hücre")])])]),
        ul(vec![li(vec![table(vec![tr(vec![td(vec![p(
            "listede tablo",
        )])])])])]),
    ]);
    let at = |index: usize| {
        session
            .editor
            .format(&session.blocks, Selection::caret(Point::new(index, 0)))
    };
    assert_eq!(at(0).heading, 2);
    assert_eq!(at(1).list, Some(Kind::BulletList));
    assert_eq!(at(2).list, Some(Kind::OrderedList));
    assert!(at(3).quote && at(3).list.is_none());
    assert!(at(4).code_block);
    assert!(at(5).table && at(5).list.is_none());
    // In a cell of a table in a list, the list is not the cell's.
    assert!(at(6).table && at(6).list.is_none());
    let _ = with;
}

use crate::caret::Point;
