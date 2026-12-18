//! `Y4`: what is pasted keeps to the page's schema and only safe links; HTML is cleaned.

use super::*;
use crate::caret::Point;
use crate::fixtures::{
    Session, code, h, li, marked, p, q, schema_errors, show, table, td, th, tl, tr, ul,
};

fn clean(html: &str) -> String {
    let nodes = from_html(html);
    let errors = schema_errors(&nodes);
    assert!(errors.is_empty(), "{errors:?} in {}", show(&nodes));
    show(&nodes)
}

fn markdown(text: &str) -> String {
    let nodes = from_markdown(text);
    let errors = schema_errors(&nodes);
    assert!(errors.is_empty(), "{errors:?} in {}", show(&nodes));
    show(&nodes)
}

#[test]
fn only_http_and_https_links_are_safe() {
    assert_eq!(
        safe_link("https://a.dev/x?y=1").as_deref(),
        Some("https://a.dev/x?y=1")
    );
    assert_eq!(safe_link(" HTTP://a.dev ").as_deref(), Some("http://a.dev"));
    for address in [
        "javascript:alert(1)",
        "JavaScript:alert(1)",
        "data:text/html,<b>x</b>",
        "file:///etc/passwd",
        "vbscript:x",
        "mailto:a@b.c",
        "https:",
        "https://",
        "/relative",
        "https://a .dev",
        "https://a.dev\u{0}x",
    ] {
        assert_eq!(safe_link(address), None, "{address}");
    }
}

#[test]
fn html_keeps_the_schemas_blocks_and_formats() {
    assert_eq!(
        clean(
            "<h1>Plan</h1><p>Bir <b>kalın</b> ve <i>italik</i>, <u>altı</u> <s>çizili</s> <code>kod</code></p>"
        ),
        "h1\"Plan\" p\"Bir <bold:kalın> ve <italic:italik>, <underline:altı> <strike:çizili> <code:kod>\""
    );
    assert_eq!(
        clean(
            "<ul><li>bir</li><li>iki<ol><li>alt</li></ol></li></ul><blockquote><p>söz</p></blockquote><pre><code>a &lt; b\n  c</code></pre><hr>"
        ),
        "ul[li[p\"bir\"] li[p\"iki\" ol[li[p\"alt\"]]]] q[p\"söz\"] code\"a < b\n  c\" hr"
    );
}

#[test]
fn html_is_cleaned_of_scripts_styles_and_addresss() {
    assert_eq!(
        clean(
            "<p onclick=\"steal()\">a<script>alert(1)</script><style>p{}</style>b<img src=x onerror=alert(1)>c</p><iframe src=\"https://x\">gizli</iframe>"
        ),
        "p\"abc\""
    );
    assert_eq!(
        clean(
            "<p><a href=\"javascript:alert(1)\">tıkla</a> <a href=\"https://routune.dev\" onclick=\"x\">site</a></p>"
        ),
        "p\"tıkla <link:site>\""
    );
    let nodes = from_html("<a href=\"https://routune.dev/a?b=1&amp;c=2\">site</a>");
    let Node::Element(paragraph) = &nodes[0] else {
        panic!()
    };
    let Node::Text(text) = &paragraph.children[0] else {
        panic!()
    };
    assert_eq!(
        link_of(&text.runs[0].marks).as_deref(),
        Some("https://routune.dev/a?b=1&c=2")
    );
    assert_eq!(
        text.runs[0].marks.get("link"),
        Some(&link_mark("https://routune.dev/a?b=1&c=2"))
    );
}

#[test]
fn html_from_other_editors_reads_as_meant() {
    // Google Docs wraps everything in a bold that is not, and writes formats in styles.
    assert_eq!(
        clean(
            "<meta charset=\"utf-8\"><b style=\"font-weight:normal;\" id=\"docs-internal-guid-1\"><p dir=\"ltr\"><span style=\"font-weight:700\">kalın</span><span style=\"font-style:italic\"> eğik</span></p></b>"
        ),
        "p\"<bold:kalın><italic: eğik>\""
    );
    // Word and browsers: comments, entities, white space between tags.
    assert_eq!(
        clean(
            "<!--StartFragment-->\n  <p>Şu&nbsp;an &amp; &#252;&#x00e7;</p>\n  <p>  iki   boşluk  </p><!--EndFragment-->"
        ),
        "p\"Şu\u{a0}an & üç\" p\"iki boşluk\""
    );
    // A line break inside a paragraph, text outside any block.
    assert_eq!(clean("satır<br>alt satır"), "p\"satır⏎alt satır\"");
    // An item outside a list makes one; a heading level beyond the page's stays a heading.
    assert_eq!(
        clean("<li>yalnız</li><h5>küçük</h5>"),
        "ul[li[p\"yalnız\"]] h5\"küçük\""
    );
}

#[test]
fn html_tasks_and_tables_follow_the_schema() {
    assert_eq!(
        clean(
            "<ul data-type=\"taskList\"><li data-type=\"taskItem\" data-checked=\"true\"><p>bitti</p></li><li data-checked=\"false\"><p>kaldı</p></li></ul>"
        ),
        "tl[ti+[p\"bitti\"] ti[p\"kaldı\"]]"
    );
    // GitHub writes to-dos as checkboxes.
    assert_eq!(
        clean(
            "<ul><li><input type=\"checkbox\" checked disabled> bitti</li><li><input type=\"checkbox\"> kaldı</li></ul>"
        ),
        "tl[ti+[p\"bitti\"] ti[p\"kaldı\"]]"
    );
    assert_eq!(
        clean(
            "<table><thead><tr><th>A</th><th>B</th></tr></thead><tbody><tr><td>1</td><td></td></tr></tbody></table>"
        ),
        "table[tr[th[p\"A\"] th[p\"B\"]] tr[td[p\"1\"] td[p\"\"]]]"
    );
    // A table inside a table gives its cells' text.
    assert_eq!(
        clean("<table><tr><td>dış<table><tr><td>iç</td></tr></table></td></tr></table>"),
        "table[tr[td[p\"dış\" p\"iç\"]]]"
    );
    // A cell without a row, cut from a bigger table.
    assert_eq!(
        clean("<table><td>tek</td></table>"),
        "table[tr[td[p\"tek\"]]]"
    );
}

#[test]
fn broken_html_does_not_break_the_page() {
    for html in [
        "<p>açık kaldı",
        "<b><i>iç içe</b></i>",
        "</li></ul>kapanış",
        "<ul><li>a<li>b</ul>",
        "<table><tr><td>a</tr></td>",
        "<p a=\"tırnak kapanmadı>metin",
        "<<<>>>",
        "&#xFFFFFFFF; &bogus; &",
        "<pre><pre>iç</pre></pre>",
        "<blockquote><li>madde</li></blockquote>",
    ] {
        clean(html);
    }
    assert_eq!(clean("<ul><li>a<li>b</ul>"), "ul[li[p\"a\"] li[p\"b\"]]");
}

#[test]
fn markdown_reads_blocks_formats_tables_and_tasks() {
    assert_eq!(
        markdown(
            "# Başlık\n\nBir **kalın**, *eğik*, ~~çizik~~ ve `kod` [site](https://routune.dev) [kötü](javascript:x)\n\n> alıntı\n\n- bir\n- iki\n\n1. a\n2. b\n\n- [ ] kaldı\n- [x] bitti\n\n```rust\nfn main() {}\n```\n\n---\n\n| A | B |\n|---|---|\n| 1 | 2 |\n"
        ),
        "h1\"Başlık\" p\"Bir <bold:kalın>, <italic:eğik>, <strike:çizik> ve <code:kod> <link:site> kötü\" q[p\"alıntı\"] ul[li[p\"bir\"] li[p\"iki\"]] ol[li[p\"a\"] li[p\"b\"]] tl[ti[p\"kaldı\"] ti+[p\"bitti\"]] code\"fn main() {}\" hr table[tr[th[p\"A\"] th[p\"B\"]] tr[td[p\"1\"] td[p\"2\"]]]"
    );
    // Raw HTML and pictures in Markdown are left out.
    assert_eq!(
        markdown("a <script>x</script> ![resim](https://x/y.png) b"),
        "p\"a x  b\""
    );
}

#[test]
fn what_looks_like_markdown_is_read_as_markdown() {
    for text in [
        "# Başlık",
        "- madde",
        "1. adım",
        "> söz",
        "**kalın** yazı",
        "[a](https://b)",
        "| a | b |",
    ] {
        assert!(looks_like_markdown(text), "{text}");
    }
    for text in [
        "Toplantı 3*4 masada",
        "fiyat - indirim",
        "e-posta: a@b.c",
        "1.5 saat",
    ] {
        assert!(!looks_like_markdown(text), "{text}");
    }
    let clip = Clip {
        text: Some("satır bir\r\nsatır *iki*".to_owned()),
        html: None,
    };
    assert_eq!(
        show(&pasted(&clip, false)),
        "p\"satır bir\" p\"satır *iki*\""
    );
    let clip = Clip {
        text: Some("**kalın**".to_owned()),
        html: Some("<p><i>eğik</i></p>".to_owned()),
    };
    assert_eq!(show(&pasted(&clip, false)), "p\"<italic:eğik>\"");
    assert_eq!(show(&pasted(&clip, true)), "p\"**kalın**\"");
}

#[test]
fn copying_gives_text_and_html_that_paste_back_the_same() {
    let tree = vec![
        h(2, "Plan"),
        p("bir kalın söz"),
        ul(vec![li(vec![p("madde")])]),
        tl(vec![crate::fixtures::ti(true, vec![p("bitti")])]),
        q(vec![p("alıntı")]),
        code("a < b"),
        table(vec![tr(vec![th(vec![p("A")])]), tr(vec![td(vec![p("1")])])]),
    ];
    let mut session = Session::new(tree);
    session.select((1, 4), (1, "bir kalın".len()));
    session.run(crate::commands::Command::Mark(MarkKind::Bold));
    let last = session.blocks.len() - 1;
    let all = Selection::new(Point::new(0, 0), Point::new(last, 1));
    let text = selected_text(&session.blocks, all);
    assert_eq!(
        text,
        "Plan\nbir kalın söz\nmadde\nbitti\nalıntı\na < b\nA\n1"
    );
    let copied = selected_tree(session.editor.tree(), &session.blocks, all);
    let html = to_html(&copied);
    assert_eq!(show(&from_html(&html)), show(session.editor.tree()));
    // Part of a block: only what is selected.
    let part = Selection::new(Point::new(1, "bir ".len()), Point::new(2, 3));
    let copied = selected_tree(session.editor.tree(), &session.blocks, part);
    assert_eq!(show(&copied), "p\"<bold:kalın> söz\" ul[li[p\"mad\"]]");
    assert_eq!(selected_text(&session.blocks, part), "kalın söz\nmad");
}

#[test]
fn a_table_is_taken_apart_for_a_cell() {
    let nodes = vec![
        p("a"),
        table(vec![tr(vec![td(vec![p("b"), ul(vec![li(vec![p("c")])])])])]),
        q(vec![table(vec![tr(vec![td(vec![p("d")])])])]),
    ];
    assert_eq!(
        show(&without_tables(nodes)),
        "p\"a\" p\"b\" ul[li[p\"c\"]] q[p\"d\"]"
    );
    let _ = marked;
}

/// Every link address in the blocks.
fn links(nodes: &[Node]) -> Vec<String> {
    let mut out = Vec::new();
    for node in nodes {
        match node {
            Node::Text(text) => out.extend(text.runs.iter().filter_map(|run| link_of(&run.marks))),
            Node::Element(element) => out.extend(links(&element.children)),
        }
    }
    out
}

proptest::proptest! {
    /// Whatever HTML or Markdown comes, the blocks keep to the schema and no other link stays.
    #[test]
    fn any_html_or_markdown_keeps_to_the_schema(
        parts in proptest::collection::vec(proptest::sample::select(vec![
            "<p>", "</p>", "<ul>", "</ul>", "<ol>", "</ol>", "<li>", "</li>", "<table>",
            "</table>", "<tr>", "</tr>", "<td>", "</td>", "<th>", "</th>", "<blockquote>",
            "</blockquote>", "<pre>", "</pre>", "<h2>", "</h2>", "<b>", "</b>", "<code>",
            "</code>", "<br>", "<hr>", "<input type=checkbox checked>", "<script>", "</script>",
            "<a href=\"javascript:x\">", "<a href=\"https://a.dev\">", "</a>", "metin", " ",
            "\n", "- ", "# ", "| a |", "**", "`", "> ", "1. ", "[x] ", "&amp;", "<",
        ]), 0..40)
    ) {
        let text: String = parts.concat();
        // Nothing at all is fine: nothing is pasted.
        for nodes in [from_html(&text), from_markdown(&text)].into_iter().filter(|nodes| !nodes.is_empty()) {
            let errors = schema_errors(&nodes);
            proptest::prop_assert!(errors.is_empty(), "{errors:?} in {} from {text:?}", show(&nodes));
            proptest::prop_assert!(links(&nodes).iter().all(|href| safe_link(href).is_some()));
        }
    }
}
