use crate::commands::Command;
use crate::document::{Element, Kind, Node};
use crate::fixtures::{Session, code, li, ol, p, ul};
use crate::tree::element;

fn typed(text: &str) -> Session {
    let mut s = Session::new(vec![p("")]);
    s.caret(0, 0).typing(text);
    s
}

fn first(s: &Session) -> Element {
    match &s.editor.tree()[0] {
        Node::Element(element) => element.clone(),
        Node::Text(_) => panic!("an element was expected"),
    }
}

#[test]
fn block_shortcuts_at_a_blocks_start() {
    assert_eq!(typed("# Başlık").show(), "h1\"Başlık\"");
    assert_eq!(typed("### x").show(), "h3\"x\"");
    assert_eq!(typed("####### x").show(), "p\"####### x\"");
    assert_eq!(typed("> alıntı").show(), "q[p\"alıntı\"]");
    assert_eq!(typed("- a").show(), "ul[li[p\"a\"]]");
    assert_eq!(typed("* a").show(), "ul[li[p\"a\"]]");
    assert_eq!(typed("+ a").show(), "ul[li[p\"a\"]]");
    assert_eq!(typed("1. a").show(), "ol[li[p\"a\"]]");
    assert_eq!(typed("[ ] a").show(), "tl[ti[p\"a\"]]");
    assert_eq!(typed("[x] a").show(), "tl[ti+[p\"a\"]]");
    assert_eq!(typed("[] a").show(), "tl[ti[p\"a\"]]");
    assert_eq!(typed("``` x").show(), "code\"x\"");
    assert_eq!(typed("~~~ x").show(), "code\"x\"");
    assert_eq!(typed("---").show(), "hr p\"\"");
    assert_eq!(typed("—-").show(), "hr p\"\"");
    assert_eq!(typed("*** a").show(), "hr p\"a\"");
    assert_eq!(typed("___ ").show(), "hr p\"\"");
    // Not in the middle of text.
    assert_eq!(typed("a # b").show(), "p\"a # b\"");
    assert_eq!(typed("a- b").show(), "p\"a- b\"");
}

#[test]
fn a_numbered_list_starts_at_its_number_and_a_code_block_has_its_language() {
    let s = typed("3. a");
    let list = first(&s);
    assert_eq!(list.kind, Kind::OrderedList);
    assert_eq!(list.start(), 3);
    let s = typed("```rust ");
    assert_eq!(first(&s).text_attribute("language"), Some("rust"));
    assert_eq!(s.show(), "code\"\"");
}

#[test]
fn text_after_the_caret_stays_in_the_new_block() {
    let mut s = Session::new(vec![p("metin")]);
    s.caret(0, 0).typing("## ");
    assert_eq!(s.show(), "h2\"metin\"");
    assert_eq!(s.at(), ("metin".to_owned(), 0));
    let mut s = Session::new(vec![p("madde")]);
    s.caret(0, 0).typing("- ");
    assert_eq!(s.show(), "ul[li[p\"madde\"]]");
    assert_eq!(s.at(), ("madde".to_owned(), 0));
}

#[test]
fn a_list_shortcut_joins_the_list_before() {
    let mut s = Session::new(vec![ul(vec![li(vec![p("a")])]), p("")]);
    s.caret(1, 0).typing("- b");
    assert_eq!(s.show(), "ul[li[p\"a\"] li[p\"b\"]]");
    // A numbered list only when the number goes on.
    let numbered = || ol(vec![li(vec![p("a")]), li(vec![p("b")])]);
    let mut s = Session::new(vec![numbered(), p("")]);
    s.caret(2, 0).typing("3. c");
    assert_eq!(s.show(), "ol[li[p\"a\"] li[p\"b\"] li[p\"c\"]]");
    let mut s = Session::new(vec![numbered(), p("")]);
    s.caret(2, 0).typing("5. c");
    assert_eq!(s.show(), "ol[li[p\"a\"] li[p\"b\"]] ol[li[p\"c\"]]");
}

#[test]
fn marks_around_text() {
    assert_eq!(typed("**kalın** ").show(), "p\"<bold:kalın> \"");
    assert_eq!(typed("__kalın__").show(), "p\"<bold:kalın>\"");
    assert_eq!(typed("a *eğik*").show(), "p\"a <italic:eğik>\"");
    assert_eq!(typed("_eğik_").show(), "p\"<italic:eğik>\"");
    assert_eq!(typed("~~çizik~~").show(), "p\"<strike:çizik>\"");
    assert_eq!(typed("`kod`").show(), "p\"<code:kod>\"");
    assert_eq!(typed("x`kod`").show(), "p\"x<code:kod>\"");
    // Text typed after it is plain.
    assert_eq!(typed("**a**b").show(), "p\"<bold:a>b\"");
    // Not inside a word, not around spaces only, not after two backticks.
    assert_eq!(typed("a*b*").show(), "p\"a*b*\"");
    assert_eq!(typed("snake_case_x").show(), "p\"snake_case_x\"");
    assert_eq!(typed("** **").show(), "p\"** **\"");
    assert_eq!(typed("``a`").show(), "p\"``a`\"");
}

#[test]
fn no_shortcuts_in_code_or_a_list_items_first_paragraph() {
    let mut s = Session::new(vec![code("")]);
    s.caret(0, 0).typing("# **a**");
    assert_eq!(s.show(), "code\"# **a**\"");
    assert_eq!(typed("`a` **b**").show(), "p\"<code:a> <bold:b>\"");
    let mut s = Session::new(vec![ul(vec![li(vec![p("")])])]);
    s.caret(0, 0).typing("# a");
    assert_eq!(s.show(), "ul[li[p\"# a\"]]");
    // A mark still works there.
    s.typing(" *b*");
    assert_eq!(s.show(), "ul[li[p\"# a <italic:b>\"]]");
}

#[test]
fn backspace_right_after_a_shortcut_puts_back_what_was_typed() {
    let mut s = typed("# ");
    assert_eq!(s.show(), "h1\"\"");
    s.backspace();
    assert_eq!(s.show(), "p\"# \"");
    assert_eq!(s.at(), ("# ".to_owned(), 2));
    // Only right after it.
    let mut s = typed("**a**");
    s.backspace();
    assert_eq!(s.show(), "p\"**a**\"");
    let mut s = typed("- ");
    s.caret(0, 0).backspace();
    assert_eq!(s.show(), "p\"\"");
}

#[test]
fn shortcuts_go_to_the_document() {
    let mut s = typed("> a");
    s.press(Command::Enter).typing("b");
    let read = s.editor.page().read();
    assert_eq!(crate::fixtures::show(&read), "q[p\"a\" p\"b\"]");
    assert!(element(&read, &[0, 1]).is_some());
}
