use proptest::prelude::*;
use yrs::updates::decoder::Decode;
use yrs::{Doc, ReadTxn, StateVector, Text as _, Transact, Update, XmlFragment, XmlOut};

use crate::caret::{Point, Selection};
use crate::commands::Command;
use crate::document::{Kind, MarkKind, Node, PAGE_FIELD, Page};
use crate::fixtures::{Session, code, h, li, p, q, show, ti, tl, ul};

/// A second copy of the page, as another person's editor holds it.
fn other(session: &Session) -> Doc {
    let doc = Doc::with_options(yrs::Options {
        offset_kind: yrs::OffsetKind::Utf16,
        ..yrs::Options::default()
    });
    let update = session.editor.page().save();
    doc.transact_mut()
        .apply_update(Update::decode_v1(&update).unwrap())
        .unwrap();
    doc
}

/// What `doc` has that the session's page has not.
fn news(session: &Session, doc: &Doc) -> Vec<u8> {
    let state = session.editor.page().doc().transact().state_vector();
    doc.transact().encode_state_as_update_v1(&state)
}

/// Types `value` at the start of the `index`th block's text in `doc`.
fn type_in(doc: &Doc, index: u32, at: u32, value: &str) {
    let root = doc.get_or_insert_xml_fragment(PAGE_FIELD);
    let mut txn = doc.transact_mut();
    let Some(XmlOut::Element(block)) = root.get(&txn, index) else {
        panic!("no block {index}");
    };
    let Some(XmlOut::Text(text)) = block.get(&txn, 0) else {
        panic!("no text in block {index}");
    };
    text.insert(&mut txn, at, value);
}

#[test]
fn undo_and_redo_go_back_and_forth_with_the_selection() {
    let mut s = Session::new(vec![p("ab")]);
    s.caret(0, 1).typing("xy");
    s.later();
    s.press(Command::Enter);
    assert_eq!(s.show(), "p\"axy\" p\"b\"");
    s.press(Command::Undo);
    assert_eq!(s.show(), "p\"axyb\"");
    assert_eq!(s.selection, Selection::caret(Point::new(0, 3)));
    s.press(Command::Undo);
    assert_eq!(s.show(), "p\"ab\"");
    assert_eq!(s.selection, Selection::caret(Point::new(0, 1)));
    assert!(!s.editor.can_undo());
    // Redo puts the caret back where it was before the undo.
    s.press(Command::Redo);
    assert_eq!(s.show(), "p\"axyb\"");
    assert_eq!(s.selection, Selection::caret(Point::new(0, 3)));
    s.press(Command::Redo);
    assert_eq!(s.show(), "p\"axy\" p\"b\"");
    assert_eq!(s.selection, Selection::caret(Point::new(1, 0)));
    assert!(!s.editor.can_redo());
}

#[test]
fn changes_close_together_are_one_step() {
    let mut s = Session::new(vec![p("")]);
    s.caret(0, 0).typing("bir");
    s.later();
    s.typing(" iki");
    s.press(Command::Undo);
    assert_eq!(s.show(), "p\"bir\"");
    s.press(Command::Undo);
    assert_eq!(s.show(), "p\"\"");
}

#[test]
fn undo_takes_back_only_ones_own_changes() {
    let mut s = Session::new(vec![p("birinci"), p("ikinci")]);
    let doc = other(&s);
    s.caret(0, 0).typing("A ");
    // Someone else types into the other paragraph meanwhile.
    type_in(&doc, 1, 0, "B ");
    let update = news(&s, &doc);
    s.blocks = s.editor.receive(&update).unwrap();
    assert_eq!(s.show(), "p\"A birinci\" p\"B ikinci\"");
    s.press(Command::Undo);
    assert_eq!(s.show(), "p\"birinci\" p\"B ikinci\"");
    assert!(!s.editor.can_undo());
    // And into the same paragraph: only the own letters go.
    s.later();
    s.caret(0, 7).typing("!");
    let doc = other(&s);
    type_in(&doc, 0, 0, "C");
    let update = news(&s, &doc);
    s.blocks = s.editor.receive(&update).unwrap();
    assert_eq!(s.show(), "p\"Cbirinci!\" p\"B ikinci\"");
    s.press(Command::Undo);
    assert_eq!(s.show(), "p\"Cbirinci\" p\"B ikinci\"");
}

#[test]
fn what_others_type_at_the_same_time_is_kept() {
    // Both edit the same paragraph before seeing each other's change.
    let mut s = Session::new(vec![p("merhaba dünya")]);
    let doc = other(&s);
    s.select((0, 0), (0, 7))
        .press(Command::Mark(MarkKind::Bold));
    s.caret(0, "merhaba dünya".len()).typing("!");
    type_in(&doc, 0, 3, "X");
    let mine = {
        let state = doc.transact().state_vector();
        s.editor
            .page()
            .doc()
            .transact()
            .encode_state_as_update_v1(&state)
    };
    let theirs = news(&s, &doc);
    s.blocks = s.editor.receive(&theirs).unwrap();
    doc.transact_mut()
        .apply_update(Update::decode_v1(&mine).unwrap())
        .unwrap();
    assert_eq!(s.show(), "p\"<bold:merXhaba> dünya!\"");
    // Both copies came to the same page.
    let theirs = Page::open(
        &doc.transact()
            .encode_state_as_update_v1(&StateVector::default()),
    );
    assert_eq!(show(&theirs.unwrap().read()), s.show());
}

#[test]
fn an_empty_page_gets_its_paragraph_when_typed_in() {
    let page = Page::new();
    let mut s = Session::open(page);
    assert_eq!(s.blocks.len(), 1);
    assert!(s.editor.tree().is_empty());
    s.caret(0, 0).typing("ilk");
    assert_eq!(s.show(), "p\"ilk\"");
    assert_eq!(show(&s.editor.page().read()), "p\"ilk\"");
}

#[test]
fn what_others_write_is_never_undone_here() {
    let mut s = Session::new(vec![p("a")]);
    let doc = other(&s);
    type_in(&doc, 0, 1, "b");
    let update = news(&s, &doc);
    s.blocks = s.editor.receive(&update).unwrap();
    assert!(!s.editor.can_undo());
    assert!(s.run(Command::Undo));
    assert_eq!(s.show(), "p\"ab\"");
}

fn tree() -> Vec<Node> {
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

fn commands() -> impl Strategy<Value = Command> {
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

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    /// Whatever is done, the page keeps to the web editor's schema, the document holds what the
    /// commands made (checked on every change), and undoing everything brings the page back.
    #[test]
    fn any_edit_keeps_the_page_whole_and_undoes(
        steps in prop::collection::vec((0usize..40, 0usize..40, 0usize..12, commands()), 1..30),
    ) {
        let start = tree();
        let mut s = Session::new(start.clone());
        for (block, offset, length, command) in steps {
            let block = block % s.blocks.len();
            let text = &s.blocks[block].text;
            let offset = text.floor_char_boundary(offset.min(text.len()));
            let end = text.floor_char_boundary((offset + length).min(text.len()));
            if s.blocks[block].is_text() {
                if length % 3 == 0 {
                    s.select((block, offset), (block, end));
                } else {
                    s.caret(block, offset);
                }
            }
            s.later();
            s.run(command);
        }
        while s.editor.can_undo() {
            s.run(Command::Undo);
        }
        prop_assert_eq!(show(s.editor.tree()), show(&start));
        prop_assert_eq!(s.editor.tree(), &start[..]);
    }
}

#[test]
fn the_tree_and_the_document_stay_the_same() {
    let s = Session::new(tree());
    let state = s.editor.page().doc().transact().state_vector();
    assert_ne!(state, StateVector::default());
    assert_eq!(s.editor.tree(), &s.editor.page().read()[..]);
}

/// yrs squashes the items an undo brings back; undoing an earlier insertion inside them then
/// deleted the letters next to it as well (patched in `vendor/yrs`). The order the items come
/// back in varies, so the edit is tried many times.
#[test]
fn undo_inside_a_block_brought_back_keeps_its_letters() {
    for _ in 0..50 {
        let mut s = Session::new(vec![code("kod\nsatır")]);
        s.select((0, 1), (0, "kod\nsat".len()));
        s.run(Command::Enter);
        s.later();
        s.run(Command::Heading(2));
        assert_eq!(s.show(), "h2\"k⏎ır\"");
        s.run(Command::Undo);
        s.run(Command::Undo);
        assert_eq!(s.show(), "code\"kod\nsatır\"");
    }
}
