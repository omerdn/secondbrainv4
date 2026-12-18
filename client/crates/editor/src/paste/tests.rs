//! `Y4`: pasted blocks join the text around the caret as in the web editor; links are only safe
//! ones.

use super::*;
use crate::clip::{Clip, from_html, pasted};
use crate::commands::Command;
use crate::fixtures::{Session, code, li, p, show, table, td, th, tr, ul};

fn paste_html(session: &mut Session, html: &str) -> bool {
    session.run(Command::Paste(from_html(html)))
}

#[test]
fn one_paragraph_goes_into_the_text() {
    let mut session = Session::new(vec![p("önce sonra")]);
    session.caret(0, "önce ".len());
    assert!(paste_html(&mut session, "<p><b>kalın</b> ve </p>"));
    assert_eq!(
        show(session.editor.tree()),
        "p\"önce <bold:kalın> vesonra\""
    );
    assert_eq!(session.selection.focus.offset, "önce kalın ve".len());
}

#[test]
fn blocks_split_the_text_around_the_caret() {
    let mut session = Session::new(vec![p("başsonu")]);
    session.caret(0, "baş".len());
    paste_html(&mut session, "<p>bir</p><ul><li>madde</li></ul><p>iki</p>");
    assert_eq!(
        show(session.editor.tree()),
        "p\"başbir\" ul[li[p\"madde\"]] p\"ikisonu\""
    );
    let focus = session.selection.focus;
    assert_eq!(
        (session.blocks[focus.block].text.as_str(), focus.offset),
        ("ikisonu", 3)
    );
    // One undo takes all of it back.
    session.later();
    session.run(Command::Undo);
    assert_eq!(show(session.editor.tree()), "p\"başsonu\"");
}

#[test]
fn blocks_take_over_an_empty_paragraph() {
    let mut session = Session::new(vec![p("a"), p(""), p("b")]);
    session.caret(1, 0);
    paste_html(&mut session, "<h2>Başlık</h2><ul><li>madde</li></ul>");
    assert_eq!(
        show(session.editor.tree()),
        "p\"a\" h2\"Başlık\" ul[li[p\"madde\"]] p\"b\""
    );
    let focus = session.selection.focus;
    assert_eq!(
        (session.blocks[focus.block].text.as_str(), focus.offset),
        ("madde", 5)
    );
}

#[test]
fn a_selection_is_replaced() {
    let mut session = Session::new(vec![p("bir iki üç"), p("dört")]);
    session.select((0, "bir ".len()), (1, "dö".len()));
    paste_html(&mut session, "<p>YENİ</p>");
    assert_eq!(show(session.editor.tree()), "p\"bir YENİrt\"");
}

#[test]
fn a_heading_keeps_its_type_when_text_goes_into_it() {
    let mut session = Session::new(vec![crate::fixtures::h(1, "BaşSon")]);
    session.caret(0, "Baş".len());
    paste_html(&mut session, "<p>orta</p><p>alt</p>");
    assert_eq!(show(session.editor.tree()), "h1\"Başorta\" p\"altSon\"");
}

#[test]
fn a_code_block_takes_only_the_text() {
    let mut session = Session::new(vec![code("ab")]);
    session.caret(0, 1);
    paste_html(&mut session, "<h1>x</h1><ul><li><b>y</b></li></ul>");
    assert_eq!(show(session.editor.tree()), "code\"ax\nyb\"");
}

#[test]
fn a_cell_gets_no_table() {
    let mut session = Session::new(vec![table(vec![
        tr(vec![th(vec![p("A")])]),
        tr(vec![td(vec![p("")])]),
    ])]);
    session.caret(1, 0);
    paste_html(
        &mut session,
        "<table><tr><td>iç1</td><td>iç2</td></tr></table>",
    );
    assert_eq!(
        show(session.editor.tree()),
        "table[tr[th[p\"A\"]] tr[td[p\"iç1\" p\"iç2\"]]]"
    );
}

#[test]
fn pasting_into_a_list_item_keeps_the_list() {
    let mut session = Session::new(vec![ul(vec![li(vec![p("ab")])])]);
    session.caret(0, 1);
    let clip = Clip {
        text: Some("x\ny".to_owned()),
        html: None,
    };
    session.run(Command::Paste(pasted(&clip, false)));
    assert_eq!(show(session.editor.tree()), "ul[li[p\"ax\" p\"yb\"]]");
}

#[test]
fn a_link_goes_on_the_selection_and_comes_off() {
    let mut session = Session::new(vec![p("bir site var")]);
    session.select((0, 4), (0, 8));
    assert!(session.run(Command::Link(Some("https://routune.dev".to_owned()))));
    assert_eq!(show(session.editor.tree()), "p\"bir <link:site> var\"");
    let format = session.editor.format(&session.blocks, session.selection);
    assert_eq!(format.link.as_deref(), Some("https://routune.dev"));
    // At the caret in the link it is found whole, and taken off whole.
    session.caret(0, 6);
    let (href, range) = link_at(session.editor.tree(), &session.blocks[0], 6).unwrap();
    assert_eq!((href.as_str(), range), ("https://routune.dev", 4..8));
    session.run(Command::Link(None));
    assert_eq!(show(session.editor.tree()), "p\"bir site var\"");
}

#[test]
fn a_link_of_another_scheme_changes_nothing() {
    let mut session = Session::new(vec![p("tıkla")]);
    session.select((0, 0), (0, "tıkla".len()));
    for address in [
        "javascript:alert(1)",
        "data:text/html,x",
        "file:///etc/passwd",
    ] {
        session.run(Command::Link(Some(address.to_owned())));
    }
    assert_eq!(show(session.editor.tree()), "p\"tıkla\"");
}

#[test]
fn a_link_without_text_writes_its_address() {
    let mut session = Session::new(vec![p("bak: ")]);
    session.caret(0, 5);
    session.run(Command::Link(Some("https://a.dev".to_owned())));
    assert_eq!(
        show(session.editor.tree()),
        "p\"bak: <link:https://a.dev>\""
    );
    assert_eq!(session.selection.focus.offset, "bak: https://a.dev".len());
}

proptest::proptest! {
    /// Whatever is pasted wherever, the page keeps to the schema (`Session::run` checks it).
    #[test]
    fn pasting_anything_anywhere_keeps_to_the_schema(
        parts in proptest::collection::vec(proptest::sample::select(vec![
            "<p>", "</p>", "<ul>", "</ul>", "<li>", "</li>", "<table>", "</table>", "<tr>",
            "<td>", "<th>", "</td>", "<blockquote>", "</blockquote>", "<pre>", "</pre>",
            "<h2>", "</h2>", "<b>", "</b>", "<br>", "<hr>", "<input type=checkbox>", "metin",
            " ", "\n",
        ]), 1..24),
        block in 0_usize..16,
        offset in 0_usize..8,
        to in 0_usize..3,
    ) {
        let mut session = Session::new(vec![
            p("paragraf"),
            crate::fixtures::h(2, "başlık"),
            ul(vec![li(vec![p("madde"), ul(vec![li(vec![p("iç")])])])]),
            crate::fixtures::tl(vec![crate::fixtures::ti(false, vec![p("iş")])]),
            crate::fixtures::q(vec![p("söz"), p("")]),
            code("kod"),
            table(vec![tr(vec![th(vec![p("A")]), th(vec![p("B")])]), tr(vec![td(vec![p("1")]), td(vec![p("")])])]),
            p(""),
        ]);
        let block = block % session.blocks.len();
        let text = session.blocks[block].text.clone();
        let at = |offset: usize| (0..=offset.min(text.len())).rev().find(|o| text.is_char_boundary(*o)).unwrap_or(0);
        let end = (block + to).min(session.blocks.len() - 1);
        if to == 0 {
            session.caret(block, at(offset));
        } else {
            let end_text = session.blocks[end].text.clone();
            let end_offset = (0..=offset.min(end_text.len())).rev().find(|o| end_text.is_char_boundary(*o)).unwrap_or(0);
            session.select((block, at(offset)), (end, end_offset));
        }
        session.run(Command::Paste(from_html(&parts.concat())));
    }
}
