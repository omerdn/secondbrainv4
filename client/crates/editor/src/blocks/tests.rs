use super::*;
use yrs::any::Number;

use crate::document::{Kind, Value};
use crate::fixtures::{element, marked, paragraph, text, with};

#[test]
fn lists_quotes_and_unknown_nodes_become_one_flat_list() {
    let root = vec![
        with(
            Kind::Heading,
            "level",
            Value::Number(Number::Int(2)),
            vec![text("Plan")],
        ),
        with(
            Kind::OrderedList,
            "start",
            Value::Number(Number::Int(3)),
            vec![
                element(Kind::ListItem, vec![paragraph("üç"), paragraph("devamı")]),
                element(
                    Kind::ListItem,
                    vec![
                        paragraph("dört"),
                        element(
                            Kind::BulletList,
                            vec![element(Kind::ListItem, vec![paragraph("iç")])],
                        ),
                    ],
                ),
            ],
        ),
        element(
            Kind::TaskList,
            vec![with(
                Kind::TaskItem,
                "checked",
                Value::Bool(true),
                vec![paragraph("bitti")],
            )],
        ),
        element(Kind::Blockquote, vec![paragraph("söz")]),
        element(Kind::Unknown("mermaid".into()), vec![]),
        element(Kind::Table, vec![]),
        element(Kind::CodeBlock, vec![text("let a = 1;")]),
    ];
    let found = blocks(&root);
    let summary: Vec<_> = found
        .iter()
        .map(|b| {
            (
                b.shape.clone(),
                b.depth,
                b.marker.clone(),
                b.quoted,
                b.text.as_str(),
            )
        })
        .collect();
    assert_eq!(
        summary,
        vec![
            (Shape::Heading(2), 0, Marker::None, false, "Plan"),
            (Shape::Paragraph, 1, Marker::Number(3), false, "üç"),
            (Shape::Paragraph, 1, Marker::None, false, "devamı"),
            (Shape::Paragraph, 1, Marker::Number(4), false, "dört"),
            (Shape::Paragraph, 2, Marker::Bullet, false, "iç"),
            (
                Shape::Paragraph,
                1,
                Marker::Task { checked: true },
                false,
                "bitti"
            ),
            (Shape::Paragraph, 0, Marker::None, true, "söz"),
            (Shape::Other("mermaid".into()), 0, Marker::None, false, ""),
            (Shape::Other("table".into()), 0, Marker::None, false, ""),
            (Shape::Code, 0, Marker::None, false, "let a = 1;"),
        ]
    );
    // The path leads back to the element in the tree.
    assert_eq!(found[4].path, vec![1, 1, 1, 0, 0]);
    assert!(!found[7].is_text() && found[9].is_text());
}

#[test]
fn marks_become_spans_and_inline_nodes_one_character() {
    let root = vec![element(
        Kind::Paragraph,
        vec![
            text("a "),
            marked("kalın", &["bold"]),
            marked(" ve eğik", &["bold", "italic"]),
            element(Kind::HardBreak, vec![]),
            marked("link", &["link", "fancy"]),
            element(Kind::Unknown("mention".into()), vec![]),
        ],
    )];
    let block = &blocks(&root)[0];
    assert_eq!(block.text, "a kalın ve eğik\nlink\u{fffc}");
    let bold = Ink {
        bold: true,
        ..Ink::default()
    };
    let link = Ink {
        link: true,
        ..Ink::default()
    };
    let spans: Vec<_> = block
        .spans
        .iter()
        .map(|s| (&block.text[s.range.clone()], s.ink))
        .collect();
    assert_eq!(
        spans,
        vec![
            ("kalın", bold),
            (
                " ve eğik",
                Ink {
                    italic: true,
                    ..bold
                }
            ),
            ("link", link),
        ]
    );
}

#[test]
fn offsets_convert_between_bytes_and_utf16() {
    let block = &blocks(&[paragraph("ağ👍🏽e\u{301}")])[0];
    // a ğ (2 bytes, 1 unit) 👍 (4, 2) 🏽 (4, 2) e ◌́ (2, 1)
    assert_eq!(block.utf16(0), 0);
    assert_eq!(block.utf16(3), 2);
    assert_eq!(block.utf16(7), 4);
    assert_eq!(block.utf16(block.text.len()), 8);
    assert_eq!(block.byte(2), 3);
    assert_eq!(block.byte(4), 7);
    // Inside a surrogate pair: the character's start.
    assert_eq!(block.byte(3), 3);
    assert_eq!(block.byte(99), block.text.len());
    for offset in [0, 1, 3, 7, 11, 12, 14] {
        assert_eq!(block.byte(block.utf16(offset)), offset);
    }
}
