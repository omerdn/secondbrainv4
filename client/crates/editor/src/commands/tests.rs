use crate::commands::Command;
use crate::document::{Kind, MarkKind, Node, Value};
use crate::fixtures::{
    Session, code, element, h, hr, li, marked, ol, p, q, show, text, ti, tl, ul,
};

fn session(tree: Vec<Node>) -> Session {
    Session::new(tree)
}

fn line(value: &str, block_id: &str) -> Node {
    let mut node = p(value);
    if let Node::Element(element) = &mut node {
        element
            .attributes
            .insert("blockId".to_owned(), Value::String(block_id.into()));
        element
            .attributes
            .insert("date".to_owned(), Value::String("2026-12-18".into()));
    }
    node
}

fn block_id(node: &Node) -> Option<String> {
    match node {
        Node::Element(element) => element.block_id().map(str::to_owned),
        Node::Text(_) => None,
    }
}

#[test]
fn typing_takes_the_marks_of_the_text_before() {
    let mut s = session(vec![element(
        Kind::Paragraph,
        vec![text("a"), marked("b", &["bold"])],
    )]);
    s.caret(0, 2).typing("c");
    assert_eq!(s.show(), "p\"a<bold:bc>\"");
    s.caret(0, 0).typing("x");
    assert_eq!(s.show(), "p\"xa<bold:bc>\"");
    assert_eq!(s.at(), ("xabc".to_owned(), 1));
}

#[test]
fn typing_replaces_the_selection_across_blocks() {
    let mut s = session(vec![p("abc"), ul(vec![li(vec![p("def")])]), p("ghi")]);
    s.select((0, 1), (2, 2)).typing("X");
    assert_eq!(s.show(), "p\"aXi\"");
    assert_eq!(s.at(), ("aXi".to_owned(), 2));
}

#[test]
fn return_splits_a_paragraph_and_ends_a_heading() {
    let mut s = session(vec![h(1, "Başlık"), p("abcd")]);
    s.caret(1, 2).press(Command::Enter);
    assert_eq!(s.show(), "h1\"Başlık\" p\"ab\" p\"cd\"");
    assert_eq!(s.at(), ("cd".to_owned(), 0));
    // At a heading's end the next block is a paragraph; inside it, a heading too.
    s.after("Başlık").press(Command::Enter);
    assert_eq!(s.show(), "h1\"Başlık\" p\"\" p\"ab\" p\"cd\"");
    s.caret(0, "Baş".len()).press(Command::Enter);
    assert_eq!(s.show(), "h1\"Baş\" h1\"lık\" p\"\" p\"ab\" p\"cd\"");
}

#[test]
fn a_process_page_line_keeps_its_entry_when_split() {
    let mut s = session(vec![line("18.12.2026 · not", "entry-1")]);
    s.caret(0, 0).press(Command::Enter);
    let tree = s.editor.tree().to_vec();
    assert_eq!(block_id(&tree[0]), None);
    assert_eq!(block_id(&tree[1]).as_deref(), Some("entry-1"));
    s.caret(1, 5).press(Command::Enter);
    let tree = s.editor.tree().to_vec();
    assert_eq!(block_id(&tree[1]).as_deref(), Some("entry-1"));
    assert_eq!(block_id(&tree[2]), None);
    // A heading made of it keeps the attributes too.
    s.caret(1, 0).press(Command::Heading(2));
    assert_eq!(block_id(&s.editor.tree()[1]).as_deref(), Some("entry-1"));
}

#[test]
fn return_in_a_list_splits_the_item_and_leaves_an_empty_one() {
    let mut s = session(vec![ul(vec![li(vec![p("ab")])])]);
    s.caret(0, 1).press(Command::Enter);
    assert_eq!(s.show(), "ul[li[p\"a\"] li[p\"b\"]]");
    s.after("b").press(Command::Enter);
    assert_eq!(s.show(), "ul[li[p\"a\"] li[p\"b\"] li[p\"\"]]");
    // An empty item at the list's end leaves it.
    s.press(Command::Enter);
    assert_eq!(s.show(), "ul[li[p\"a\"] li[p\"b\"]] p\"\"");
    assert_eq!(s.at(), (String::new(), 0));
}

#[test]
fn return_in_an_empty_inner_item_goes_one_level_out() {
    let mut s = session(vec![ul(vec![li(vec![p("a"), ul(vec![li(vec![p("")])])])])]);
    s.caret(1, 0).press(Command::Enter);
    assert_eq!(s.show(), "ul[li[p\"a\"] li[p\"\"]]");
}

#[test]
fn a_new_to_do_item_is_not_ticked() {
    let mut s = session(vec![tl(vec![ti(true, vec![p("ab")])])]);
    s.after("ab").press(Command::Enter);
    assert_eq!(s.show(), "tl[ti+[p\"ab\"] ti[p\"\"]]");
    // At an item's start an empty item comes above, and this one stays ticked.
    s.caret(0, 0).press(Command::Enter);
    assert_eq!(s.show(), "tl[ti[p\"\"] ti+[p\"ab\"] ti[p\"\"]]");
}

#[test]
fn return_in_a_code_block_is_a_new_line_and_a_third_one_leaves_it() {
    let mut s = session(vec![code("x")]);
    s.after("x").press(Command::Enter).press(Command::Enter);
    assert_eq!(s.show(), "code\"x\n\n\"");
    s.press(Command::Enter);
    assert_eq!(s.show(), "code\"x\" p\"\"");
    assert_eq!(s.selection.focus.block, 1);
    // Shift+Return leaves it at once.
    s.caret(0, 1).press(Command::HardBreak);
    assert_eq!(s.show(), "code\"x\" p\"\" p\"\"");
}

#[test]
fn return_in_an_empty_quoted_paragraph_leaves_the_quote() {
    let mut s = session(vec![q(vec![p("a"), p("")])]);
    s.caret(1, 0).press(Command::Enter);
    assert_eq!(s.show(), "q[p\"a\"] p\"\"");
}

#[test]
fn shift_return_is_a_line_break() {
    let mut s = session(vec![p("ab")]);
    s.caret(0, 1).press(Command::HardBreak).typing("c");
    assert_eq!(s.show(), "p\"a⏎cb\"");
}

#[test]
fn backspace_at_an_items_start_moves_it_out() {
    let mut s = session(vec![ul(vec![li(vec![p("a")]), li(vec![p("b")])])]);
    s.caret(1, 0).backspace();
    assert_eq!(s.show(), "ul[li[p\"a\"]] p\"b\"");
    assert_eq!(s.at(), ("b".to_owned(), 0));
    // Then it joins the item above.
    s.backspace();
    assert_eq!(s.show(), "ul[li[p\"ab\"]]");
    assert_eq!(s.at(), ("ab".to_owned(), 1));

    let mut s = session(vec![ul(vec![li(vec![p("a"), ul(vec![li(vec![p("b")])])])])]);
    s.caret(1, 0).backspace();
    assert_eq!(s.show(), "ul[li[p\"a\"] li[p\"b\"]]");
}

#[test]
fn backspace_at_a_blocks_start_joins_it_to_the_one_before() {
    let mut s = session(vec![p("ab"), h(2, "cd")]);
    s.caret(1, 0).backspace();
    assert_eq!(s.show(), "p\"abcd\"");
    assert_eq!(s.at(), ("abcd".to_owned(), 2));
    // An empty paragraph before a heading goes; the heading stays.
    let mut s = session(vec![p(""), h(2, "T")]);
    s.caret(1, 0).backspace();
    assert_eq!(s.show(), "h2\"T\"");
    // An empty heading at the page's start becomes a paragraph.
    let mut s = session(vec![h(1, ""), p("x")]);
    s.caret(0, 0).backspace();
    assert_eq!(s.show(), "p\"\" p\"x\"");
    // In a quote the block leaves it.
    let mut s = session(vec![q(vec![p("a"), p("b")])]);
    s.caret(1, 0).backspace();
    assert_eq!(s.show(), "q[p\"a\"] p\"b\"");
    // A rule before goes.
    let mut s = session(vec![p("a"), hr(), p("b")]);
    s.caret(2, 0).backspace();
    assert_eq!(s.show(), "p\"a\" p\"b\"");
}

#[test]
fn backspace_and_delete_take_characters_words_and_selections() {
    let mut s = session(vec![p("merhaba dünya 👍🏽")]);
    s.after("merhaba dünya 👍🏽").backspace();
    assert_eq!(s.show(), "p\"merhaba dünya \"");
    let end = s.selection.focus.offset;
    s.press(Command::Delete {
        forward: false,
        to: Some(8),
    });
    assert_eq!(s.show(), "p\"merhaba \"");
    assert_eq!(s.at().1, 8);
    assert!(end > 8);
    s.caret(0, 0).delete(true);
    assert_eq!(s.show(), "p\"erhaba \"");
    s.select((0, 1), (0, 4)).backspace();
    assert_eq!(s.show(), "p\"eba \"");
}

#[test]
fn delete_at_a_blocks_end_joins_the_next() {
    let mut s = session(vec![p("ab"), p("cd")]);
    s.caret(0, 2).delete(true);
    assert_eq!(s.show(), "p\"abcd\"");
    // What follows the next block in its item stays.
    let mut s = session(vec![
        p("a"),
        ul(vec![li(vec![p("b"), ul(vec![li(vec![p("c")])])])]),
    ]);
    s.caret(0, 1).delete(true);
    assert_eq!(s.show(), "p\"ab\" ul[li[p\"c\"]]");
    // An empty block goes and the next keeps its type.
    let mut s = session(vec![p(""), h(1, "T")]);
    s.caret(0, 0).delete(true);
    assert_eq!(s.show(), "h1\"T\"");
}

#[test]
fn tab_and_shift_tab_move_items_in_and_out() {
    let mut s = session(vec![ul(vec![li(vec![p("a")]), li(vec![p("b")])])]);
    // Outside a list Tab is not the page's.
    let mut outside = session(vec![p("x")]);
    assert!(!outside.run(Command::Indent));
    // The first item cannot go in; the key is still taken.
    assert!(s.caret(0, 0).run(Command::Indent));
    assert_eq!(s.show(), "ul[li[p\"a\"] li[p\"b\"]]");
    s.caret(1, 1).press(Command::Indent);
    assert_eq!(s.show(), "ul[li[p\"a\" ul[li[p\"b\"]]]]");
    assert_eq!(s.at(), ("b".to_owned(), 1));
    s.press(Command::Outdent);
    assert_eq!(s.show(), "ul[li[p\"a\"] li[p\"b\"]]");
    s.press(Command::Outdent);
    assert_eq!(s.show(), "ul[li[p\"a\"]] p\"b\"");
}

#[test]
fn an_item_goes_into_the_list_already_inside_the_one_above() {
    let mut s = session(vec![ul(vec![
        li(vec![p("a"), ul(vec![li(vec![p("x")])])]),
        li(vec![p("b")]),
    ])]);
    s.after("b").press(Command::Indent);
    assert_eq!(s.show(), "ul[li[p\"a\" ul[li[p\"x\"] li[p\"b\"]]]]");
}

#[test]
fn an_item_moving_out_takes_the_items_after_it() {
    let mut s = session(vec![ul(vec![li(vec![
        p("a"),
        ul(vec![li(vec![p("b")]), li(vec![p("c")]), li(vec![p("d")])]),
    ])])]);
    s.after("c").press(Command::Outdent);
    assert_eq!(
        s.show(),
        "ul[li[p\"a\" ul[li[p\"b\"]]] li[p\"c\" ul[li[p\"d\"]]]]"
    );
    let mut s = session(vec![ul(vec![
        li(vec![p("a")]),
        li(vec![p("b")]),
        li(vec![p("c")]),
    ])]);
    s.after("b").press(Command::Outdent);
    assert_eq!(s.show(), "ul[li[p\"a\"]] p\"b\" ul[li[p\"c\"]]");
}

#[test]
fn selected_items_move_together() {
    let mut s = session(vec![ul(vec![
        li(vec![p("a")]),
        li(vec![p("b")]),
        li(vec![p("c")]),
    ])]);
    s.select((1, 0), (2, 1)).press(Command::Indent);
    assert_eq!(s.show(), "ul[li[p\"a\" ul[li[p\"b\"] li[p\"c\"]]]]");
    assert_eq!(s.selection.anchor.block, 1);
    assert_eq!(s.selection.focus.block, 2);
    s.press(Command::Outdent);
    assert_eq!(s.show(), "ul[li[p\"a\"] li[p\"b\"] li[p\"c\"]]");
}

#[test]
fn a_mark_toggles_on_the_selection() {
    let mut s = session(vec![p("abc"), code("x")]);
    s.select((0, 0), (0, 2))
        .press(Command::Mark(MarkKind::Bold));
    assert_eq!(s.show(), "p\"<bold:ab>c\" code\"x\"");
    s.press(Command::Mark(MarkKind::Bold));
    assert_eq!(s.show(), "p\"abc\" code\"x\"");
    // Partly bold: all of it becomes bold.
    s.select((0, 1), (0, 3))
        .press(Command::Mark(MarkKind::Bold));
    s.select((0, 0), (1, 1))
        .press(Command::Mark(MarkKind::Bold));
    assert_eq!(s.show(), "p\"<bold:abc>\" code\"x\"");
    // Code keeps every other mark away.
    s.select((0, 0), (0, 3))
        .press(Command::Mark(MarkKind::Code));
    assert_eq!(s.show(), "p\"<code:abc>\" code\"x\"");
    s.press(Command::Mark(MarkKind::Italic));
    assert_eq!(s.show(), "p\"<code:abc>\" code\"x\"");
}

#[test]
fn a_mark_with_nothing_selected_is_for_the_text_typed_next() {
    let mut s = session(vec![p("ab")]);
    s.caret(0, 1)
        .press(Command::Mark(MarkKind::Bold))
        .typing("xy");
    assert_eq!(s.show(), "p\"a<bold:xy>b\"");
    s.press(Command::Mark(MarkKind::Bold)).typing("z");
    assert_eq!(s.show(), "p\"a<bold:xy>zb\"");
    // Moving the caret forgets it.
    s.press(Command::Mark(MarkKind::Italic))
        .caret(0, 0)
        .typing("w");
    assert_eq!(s.show(), "p\"wa<bold:xy>zb\"");
}

#[test]
fn headings_and_code_blocks_toggle() {
    let mut s = session(vec![p("a"), p("b")]);
    s.caret(0, 0).press(Command::Heading(2));
    assert_eq!(s.show(), "h2\"a\" p\"b\"");
    s.press(Command::Heading(2));
    assert_eq!(s.show(), "p\"a\" p\"b\"");
    s.select((0, 0), (1, 1)).press(Command::Heading(3));
    assert_eq!(s.show(), "h3\"a\" h3\"b\"");
    s.press(Command::Paragraph);
    assert_eq!(s.show(), "p\"a\" p\"b\"");

    // A code block holds plain text: marks go, line breaks become new lines and come back.
    let mut s = session(vec![element(
        Kind::Paragraph,
        vec![
            marked("a", &["bold"]),
            element(Kind::HardBreak, Vec::new()),
            text("b"),
        ],
    )]);
    s.caret(0, 0).press(Command::Code);
    assert_eq!(s.show(), "code\"a\nb\"");
    s.press(Command::Code);
    assert_eq!(s.show(), "p\"a⏎b\"");
}

#[test]
fn a_heading_made_of_a_list_items_paragraph_leaves_the_list() {
    let mut s = session(vec![ul(vec![li(vec![p("a")]), li(vec![p("b")])])]);
    s.after("b").press(Command::Heading(1));
    assert_eq!(s.show(), "ul[li[p\"a\"]] h1\"b\"");
    let mut s = session(vec![ul(vec![li(vec![p("a"), ul(vec![li(vec![p("b")])])])])]);
    s.after("b").press(Command::Code);
    assert_eq!(s.show(), "ul[li[p\"a\"]] code\"b\"");
}

#[test]
fn lists_toggle_change_kind_and_join() {
    let mut s = session(vec![p("a"), h(1, "b")]);
    s.select((0, 0), (1, 1))
        .press(Command::List(Kind::BulletList));
    assert_eq!(s.show(), "ul[li[p\"a\"] li[p\"b\"]]");
    s.press(Command::List(Kind::OrderedList));
    assert_eq!(s.show(), "ol[li[p\"a\"] li[p\"b\"]]");
    s.press(Command::List(Kind::TaskList));
    assert_eq!(s.show(), "tl[ti[p\"a\"] ti[p\"b\"]]");
    s.press(Command::List(Kind::TaskList));
    assert_eq!(s.show(), "p\"a\" p\"b\"");

    let mut s = session(vec![
        ul(vec![li(vec![p("a")])]),
        p("b"),
        ul(vec![li(vec![p("c")])]),
    ]);
    s.after("b").press(Command::List(Kind::BulletList));
    assert_eq!(s.show(), "ul[li[p\"a\"] li[p\"b\"] li[p\"c\"]]");
    assert_eq!(s.at(), ("b".to_owned(), 1));
}

#[test]
fn quotes_toggle() {
    let mut s = session(vec![p("a"), p("b"), p("c")]);
    s.select((0, 0), (1, 1)).press(Command::Quote);
    assert_eq!(s.show(), "q[p\"a\" p\"b\"] p\"c\"");
    s.caret(1, 0).press(Command::Quote);
    assert_eq!(s.show(), "q[p\"a\"] p\"b\" p\"c\"");
    // A list item's first paragraph cannot be quoted alone.
    let mut s = session(vec![ul(vec![li(vec![p("a")])])]);
    s.caret(0, 0).press(Command::Quote);
    assert_eq!(s.show(), "ul[li[p\"a\"]]");
}

#[test]
fn a_to_do_item_ticks() {
    let mut s = session(vec![tl(vec![ti(false, vec![p("a")])]), p("b")]);
    s.press(Command::Task(0));
    assert_eq!(s.show(), "tl[ti+[p\"a\"]] p\"b\"");
    s.press(Command::Task(0));
    assert_eq!(s.show(), "tl[ti[p\"a\"]] p\"b\"");
    // A block that does not start a to-do item has nothing to tick.
    assert!(s.run(Command::Task(1)));
    assert_eq!(s.show(), "tl[ti[p\"a\"]] p\"b\"");
}

#[test]
fn deleting_a_whole_list_leaves_a_paragraph() {
    let mut s = session(vec![ol(vec![li(vec![p("a")]), li(vec![p("b")])])]);
    s.select((0, 0), (1, 1)).backspace();
    assert_eq!(s.show(), "ol[li[p\"\"]]");
    s.backspace();
    assert_eq!(s.show(), "p\"\"");
    assert_eq!(show(s.editor.tree()), "p\"\"");
}
