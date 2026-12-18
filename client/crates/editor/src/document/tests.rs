use std::collections::HashMap;

use proptest::prelude::*;
use yrs::any::Number;

use super::*;

/// A page the web editor's own pieces made (`tests/fixtures/make-page.cjs`).
const WEB_PAGE: &[u8] = include_bytes!("../../tests/fixtures/web-page.bin");

fn element(node: &Node) -> &Element {
    match node {
        Node::Element(element) => element,
        Node::Text(_) => panic!("an element was expected: {node:?}"),
    }
}

/// The text under a node, marks left out.
fn letters(nodes: &[Node]) -> String {
    nodes
        .iter()
        .map(|node| match node {
            Node::Text(text) => text
                .runs
                .iter()
                .map(|run| match &run.insert {
                    Insert::Text(text) => text.clone(),
                    Insert::Embed(_) => String::new(),
                })
                .collect(),
            Node::Element(element) if element.kind == Kind::HardBreak => "\n".to_owned(),
            Node::Element(element) => letters(&element.children),
        })
        .collect()
}

fn string(value: &str) -> Value {
    Any::String(value.into())
}

#[test]
fn a_page_from_the_web_editor_reads_as_typed_nodes() {
    let page = Page::open(WEB_PAGE).unwrap();
    let body = page.read();
    let kinds: Vec<_> = body.iter().map(|node| element(node).kind.clone()).collect();
    assert_eq!(
        kinds,
        [
            Kind::Heading,
            Kind::Paragraph,
            Kind::Paragraph,
            Kind::BulletList,
            Kind::OrderedList,
            Kind::TaskList,
            Kind::Blockquote,
            Kind::CodeBlock,
            Kind::HorizontalRule,
            Kind::Table,
            Kind::Embed,
            Kind::LinkPreview,
            Kind::Paragraph,
        ]
    );
    let heading = element(&body[0]);
    assert_eq!(heading.level(), 1);
    assert_eq!(letters(&heading.children), "Haftalık plan");

    // Marks, a line break and what was typed later, with letters outside ASCII.
    let paragraph = element(&body[1]);
    assert_eq!(
        letters(&paragraph.children),
        "Önce Düz, kalın ve eğik altı çizili, üstü çizili, kod ve bağlantı\nikinci satır 🙂"
    );
    let Node::Text(first) = &paragraph.children[0] else {
        panic!("text first")
    };
    let marked = |wanted: &str| {
        first
            .runs
            .iter()
            .find(|run| run.insert == Insert::Text(wanted.to_owned()))
            .map(|run| run.mark_kinds().collect::<Vec<_>>())
    };
    assert_eq!(marked("kalın"), Some(vec![MarkKind::Bold]));
    assert_eq!(
        marked("eğik altı çizili"),
        Some(vec![MarkKind::Italic, MarkKind::Underline])
    );
    assert_eq!(marked("üstü çizili"), Some(vec![MarkKind::Strike]));
    assert_eq!(marked("kod"), Some(vec![MarkKind::Code]));
    let link = first
        .runs
        .iter()
        .find(|run| run.insert == Insert::Text("bağlantı".to_owned()))
        .unwrap();
    let Some(Any::Map(link)) = link.marks.get("link") else {
        panic!("a link mark")
    };
    assert_eq!(link.get("href"), Some(&string("https://example.com/a?b=1")));
    assert_eq!(element(&paragraph.children[1]).kind, Kind::HardBreak);

    // The process page line keeps its tie to the entry (T3).
    let line = element(&body[2]);
    assert_eq!(
        line.block_id(),
        Some("0b8a3c2e-5d1f-4c55-9a51-7f0f5d1c9e11")
    );
    assert_eq!(line.date(), Some("2026-12-17"));

    let bullets = element(&body[3]);
    let nested = element(&element(&bullets.children[0]).children[1]);
    assert_eq!(nested.kind, Kind::BulletList);
    assert_eq!(letters(&nested.children), "iç içe");
    assert_eq!(element(&body[4]).start(), 3);
    let tasks = element(&body[5]);
    assert!(element(&tasks.children[0]).checked());
    assert!(!element(&tasks.children[1]).checked());
    let code = element(&body[7]);
    assert_eq!(code.text_attribute("language"), Some("rust"));
    assert_eq!(
        letters(&code.children),
        "fn main() {\n    println!(\"ı\");\n}"
    );

    let table = element(&body[9]);
    let header = element(&element(&table.children[0]).children[1]);
    assert_eq!(header.kind, Kind::TableHeader);
    assert_eq!(
        header.attributes.get("colwidth"),
        Some(&Any::Array(vec![Any::Number(Number::Int(120))].into()))
    );
    let cell = element(&element(&table.children[1]).children[0]);
    assert_eq!(cell.number_attribute("colspan"), Some(2.0));

    let embed = element(&body[10]);
    assert_eq!(embed.text_attribute("provider"), Some("youtube"));
    let card = element(&body[11]);
    assert_eq!(card.text_attribute("title"), Some("Örnek"));
    // y-prosemirror leaves out attributes that are null.
    assert_eq!(card.attributes.get("image"), None);
}

/// Opening a page and saving it again changes nothing: not a letter, attribute or mark. (The
/// bytes may differ: yrs writes the keys of a mark's attributes in no fixed order.)
#[test]
fn a_page_from_the_web_editor_saves_unchanged() {
    let web = Page::open(WEB_PAGE).unwrap();
    let again = Page::open(&web.save()).unwrap();
    assert_same(&again, &web);
}

/// Two pages hold the same edits and the same tree.
fn assert_same(page: &Page, other: &Page) {
    assert_eq!(page.read(), other.read());
    assert_eq!(
        page.doc().transact().state_vector(),
        other.doc().transact().state_vector()
    );
    // Neither has anything the other is missing.
    for (from, to) in [(page, other), (other, page)] {
        let missing = from
            .doc()
            .transact()
            .encode_state_as_update_v1(&to.doc().transact().state_vector());
        let update = <yrs::Update as yrs::updates::decoder::Decode>::decode_v1(&missing).unwrap();
        assert!(update.is_empty(), "{update:?}");
    }
}

/// The tree, written into a new page, reads back the same.
#[test]
fn a_page_from_the_web_editor_survives_being_written_again() {
    let body = Page::open(WEB_PAGE).unwrap().read();
    let copy = Page::new();
    copy.append(&body);
    assert_eq!(copy.read(), body);
    assert_eq!(Page::open(&copy.save()).unwrap().read(), body);
}

/// Lines the server adds to a process page (T3) keep `blockId` and `date` through a copy.
#[test]
fn server_line_attributes_are_kept() {
    let page = Page::new();
    {
        let root = page.doc().get_or_insert_xml_fragment(PAGE_FIELD);
        let mut txn = page.doc().transact_mut();
        let line = root.push_back(&mut txn, XmlElementPrelim::empty("paragraph"));
        line.insert_attribute(&mut txn, "blockId", "4a0e7c8e-0000-4000-8000-000000000001");
        line.insert_attribute(&mut txn, "date", "2026-12-18");
        line.push_back(&mut txn, XmlTextPrelim::new("18 Ara · 3 km"));
    }
    let copy = Page::new();
    copy.append(&page.read());
    let body = copy.read();
    let line = element(&body[0]);
    assert_eq!(
        line.block_id(),
        Some("4a0e7c8e-0000-4000-8000-000000000001")
    );
    assert_eq!(line.date(), Some("2026-12-18"));
}

#[test]
fn unknown_nodes_and_marks_are_kept() {
    let mut mention = Element::new(Kind::from_tag("mention"));
    mention.attributes.insert("id".to_owned(), string("ada"));
    let mut highlight = Run::text("önemli");
    highlight.marks.insert(
        "highlight".to_owned(),
        Any::Map(Arc::new(HashMap::from([(
            "color".to_owned(),
            string("#ff0"),
        )]))),
    );
    let mut callout = Element::new(Kind::from_tag("callout"));
    callout
        .attributes
        .insert("tone".to_owned(), string("uyarı"));
    let mut paragraph = Element::new(Kind::Paragraph);
    paragraph.children = vec![
        Node::Text(Text {
            runs: vec![highlight],
            attributes: Attributes::new(),
        }),
        Node::Element(mention),
    ];
    callout.children = vec![Node::Element(paragraph)];
    let body = vec![Node::Element(callout)];

    let page = Page::new();
    page.append(&body);
    let read = Page::open(&page.save()).unwrap().read();
    assert_eq!(read, body);
    let callout = element(&read[0]);
    assert_eq!(callout.kind, Kind::Unknown("callout".to_owned()));
    let Node::Text(text) = &element(&callout.children[0]).children[0] else {
        panic!("text")
    };
    assert_eq!(
        text.runs[0].mark_kinds().collect::<Vec<_>>(),
        [MarkKind::Unknown("highlight".to_owned())]
    );
}

#[test]
fn a_heading_level_and_list_start_fall_back_when_odd() {
    let mut heading = Element::new(Kind::Heading);
    assert_eq!(heading.level(), 1);
    heading.attributes.insert("level".to_owned(), string("3"));
    assert_eq!(heading.level(), 3);
    heading
        .attributes
        .insert("level".to_owned(), Any::Number(Number::Int(9)));
    assert_eq!(heading.level(), 1);
    let list = Element::new(Kind::OrderedList);
    assert_eq!(list.start(), 1);
}

#[test]
fn bad_bytes_are_refused() {
    assert!(Page::open(&[0xff, 0x01, 0x02]).is_err());
}

/// The node and mark types with their attributes, in the web schema's own words
/// (`schemaFingerprint` in `schema.ts`). Two editors with the same list read and write the same
/// pages.
#[test]
fn the_schema_is_the_web_editors() {
    let mut lines: Vec<String> = Kind::ALL
        .iter()
        .map(|kind| format!("node {}({})", kind.tag(), kind.attribute_names().join(",")))
        .chain(
            MarkKind::ALL
                .iter()
                .map(|mark| format!("mark {}({})", mark.name(), mark.attribute_names().join(","))),
        )
        .chain(["node doc()".to_owned(), "node text()".to_owned()])
        .collect();
    lines.sort();
    assert_eq!(
        lines,
        [
            "mark bold()",
            "mark code()",
            "mark italic()",
            "mark link(class,href,rel,target,title)",
            "mark strike()",
            "mark underline()",
            "node blockquote()",
            "node bulletList()",
            "node codeBlock(language)",
            "node doc()",
            "node embed(provider,src,url)",
            "node hardBreak()",
            "node heading(level)",
            "node horizontalRule()",
            "node linkPreview(description,image,site,title,url)",
            "node listItem()",
            "node orderedList(start,type)",
            "node paragraph(blockId,date)",
            "node table()",
            "node tableCell(align,colspan,colwidth,rowspan)",
            "node tableHeader(align,colspan,colwidth,rowspan)",
            "node tableRow()",
            "node taskItem(checked)",
            "node taskList()",
            "node text()",
        ]
    );
    for kind in Kind::ALL {
        assert_eq!(Kind::from_tag(kind.tag()), kind);
    }
    for mark in MarkKind::ALL {
        assert_eq!(MarkKind::from_name(mark.name()), mark);
    }
}

/// The model is independent of the interface.
#[test]
fn the_model_does_not_know_the_interface() {
    let source = include_str!("../document.rs");
    for word in [
        "slint",
        concat!("client", "_ui"),
        concat!("client", "_core"),
    ] {
        assert!(!source.contains(word), "document.rs mentions {word}");
    }
}

// --- random pages --------------------------------------------------------------------------

const TAGS: &[&str] = &[
    "paragraph",
    "heading",
    "blockquote",
    "bulletList",
    "listItem",
    "taskItem",
    "codeBlock",
    "hardBreak",
    "table",
    "tableCell",
    "embed",
    "linkPreview",
    "callout",
    "mention",
];
const NAMES: &[&str] = &[
    "blockId", "date", "level", "checked", "start", "colwidth", "src", "x-new",
];
const MARKS: &[&str] = &["bold", "italic", "link", "code", "highlight", "comment--a1"];

fn value() -> impl Strategy<Value = Value> {
    any_value(true)
}

/// Marks and embedded values are written as JSON by Yjs: no bytes, and a whole number reads back as one.
fn json_value() -> impl Strategy<Value = Value> {
    any_value(false)
}

fn any_value(bytes: bool) -> impl Strategy<Value = Value> {
    let leaf = prop_oneof![
        Just(Any::Null),
        any::<bool>().prop_map(Any::Bool),
        (-1_000_000_i64..1_000_000).prop_map(|n| Any::Number(Number::Int(n))),
        (-1_000_000_i64..1_000_000).prop_map(|n| Any::Number(Number::Float(n as f64 + 0.25))),
        "[a-zA-ZçğıöşüÇĞİÖŞÜ0-9 :/.-]{0,12}".prop_map(|s| Any::String(s.into())),
        prop::collection::vec(any::<u8>(), 0..4).prop_map(move |b| if bytes {
            Any::Buffer(b.into())
        } else {
            Any::Null
        }),
    ];
    leaf.prop_recursive(2, 8, 3, |inner| {
        prop_oneof![
            prop::collection::vec(inner.clone(), 0..3).prop_map(|v| Any::Array(v.into())),
            prop::collection::hash_map("[a-z]{1,4}", inner, 0..3)
                .prop_map(|m| Any::Map(Arc::new(m))),
        ]
    })
}

fn attributes() -> impl Strategy<Value = Attributes> {
    prop::collection::btree_map(
        prop::sample::select(NAMES).prop_map(str::to_owned),
        value(),
        0..4,
    )
}

fn run() -> impl Strategy<Value = Run> {
    let marks = prop::collection::btree_map(
        prop::sample::select(MARKS).prop_map(str::to_owned),
        // Null means "no mark" to Yjs; it is never stored.
        json_value().prop_filter("a mark has a value", |value| *value != Any::Null),
        0..3,
    );
    let insert = prop_oneof![
        4 => "[a-zçğıöşü 🙂\n]{1,8}".prop_map(Insert::Text),
        // Strings would read back as text.
        1 => json_value()
            .prop_filter("an embed is not a string", |value| !matches!(value, Any::String(_)))
            .prop_map(Insert::Embed),
    ];
    (insert, marks).prop_map(|(insert, marks)| Run { insert, marks })
}

/// Yjs gives text back with neighbouring runs of the same marks joined.
fn joined(runs: Vec<Run>) -> Vec<Run> {
    let mut out: Vec<Run> = Vec::new();
    for run in runs {
        if let (Some(last), Insert::Text(more)) = (out.last_mut(), &run.insert)
            && let Insert::Text(text) = &mut last.insert
            && last.marks == run.marks
        {
            text.push_str(more);
            continue;
        }
        out.push(run);
    }
    out
}

fn node() -> impl Strategy<Value = Node> {
    let text = (prop::collection::vec(run(), 0..4), attributes()).prop_map(|(runs, attributes)| {
        Node::Text(Text {
            runs: joined(runs),
            attributes,
        })
    });
    let leaf = prop_oneof![
        text,
        (prop::sample::select(TAGS), attributes()).prop_map(|(tag, attributes)| {
            Node::Element(Element {
                kind: Kind::from_tag(tag),
                attributes,
                children: Vec::new(),
            })
        }),
    ];
    leaf.prop_recursive(4, 40, 4, |inner| {
        (
            prop::sample::select(TAGS),
            attributes(),
            prop::collection::vec(inner, 0..4),
        )
            .prop_map(|(tag, attributes, children)| {
                Node::Element(Element {
                    kind: Kind::from_tag(tag),
                    attributes,
                    children,
                })
            })
    })
}

proptest! {
    /// Any page, opened and saved, keeps every node, attribute, letter and mark; written again
    /// from the model, it reads the same.
    #[test]
    fn any_page_survives_open_save_and_rewrite(body in prop::collection::vec(node(), 0..5)) {
        let made = Page::new();
        made.append(&body);
        let saved = made.save();

        let opened = Page::open(&saved).unwrap();
        prop_assert_eq!(&opened.read(), &body);
        assert_same(&opened, &made);

        let rewritten = Page::new();
        rewritten.append(&opened.read());
        prop_assert_eq!(&rewritten.read(), &body);
    }
}
