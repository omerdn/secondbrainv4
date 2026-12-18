use crate::document::{Kind, Marks, Node};
use crate::fixtures::{element, marked, p, show, text};
use crate::tree::{
    code_inline, concat_inline, inline_len, marks_at, plain, plain_mark, prose_inline,
    remove_inline, split_inline, text_piece, update_marks,
};

fn inline(node: &Node) -> Vec<Node> {
    match node {
        Node::Element(element) => element.children.clone(),
        Node::Text(_) => Vec::new(),
    }
}

fn line(children: Vec<Node>) -> String {
    show(&[element(Kind::Paragraph, children)])
}

#[test]
fn offsets_count_bytes_as_the_blocks_do() {
    let content = vec![
        text("İğ"),
        element(Kind::HardBreak, Vec::new()),
        marked("ü", &["bold"]),
        element(Kind::Unknown("mention".into()), Vec::new()),
    ];
    assert_eq!(plain(&content), "İğ\nü\u{fffc}");
    assert_eq!(inline_len(&content), plain(&content).len());
    let (left, right) = split_inline(content.clone(), 4);
    assert_eq!(line(left.clone()), "p\"İğ\"");
    assert_eq!(line(right.clone()), "p\"⏎<bold:ü>[mention]\"");
    assert_eq!(line(concat_inline(left, right)), line(content));
}

#[test]
fn texts_join_and_marks_are_kept_apart() {
    let mut content = inline(&p("abc"));
    update_marks(&mut content, 1, 2, |marks| {
        marks.insert("bold".into(), plain_mark());
    });
    assert_eq!(line(content.clone()), "p\"a<bold:b>c\"");
    assert!(marks_at(&content, 2).contains_key("bold"));
    assert!(!marks_at(&content, 1).contains_key("bold"));
    assert!(marks_at(&content, 0).is_empty());
    let removed = remove_inline(&mut content, 1, 2);
    assert_eq!(line(content.clone()), "p\"ac\"");
    assert_eq!(line(removed), "p\"<bold:b>\"");
    // Plain pieces join the plain text around them into one run.
    let joined = concat_inline(content, text_piece("d", Marks::new()));
    assert_eq!(joined.len(), 1);
    assert_eq!(line(joined), "p\"acd\"");
}

#[test]
fn code_holds_plain_text_and_prose_holds_breaks() {
    let content = vec![
        marked("a", &["bold"]),
        element(Kind::HardBreak, Vec::new()),
        text("b"),
    ];
    let code = code_inline(&content).unwrap();
    assert_eq!(line(code.clone()), "p\"a\nb\"");
    assert_eq!(line(prose_inline(code)), "p\"a⏎b\"");
    let other = vec![element(Kind::Unknown("mention".into()), Vec::new())];
    assert!(code_inline(&other).is_none());
}
