use super::*;
use crate::blocks::blocks;
use crate::fixtures::{long_page, page, paragraph, typesetter};

#[test]
fn only_changed_blocks_are_measured_again() {
    let mut root = long_page(10_000);
    let mut sheet = Sheet::new(typesetter(), 720.0);
    sheet.set_blocks(blocks(&root));
    assert_eq!(sheet.measured(), root.len());
    let height = sheet.height();

    // A letter typed into one paragraph.
    root[60] = paragraph("yeni harf eklendi");
    sheet.set_blocks(blocks(&root));
    assert_eq!(sheet.measured(), root.len() + 1);

    // A paragraph added at the top moves every block, but none is measured again.
    root.insert(0, paragraph("en üste"));
    sheet.set_blocks(blocks(&root));
    assert_eq!(sheet.measured(), root.len() + 1);
    assert!(sheet.height() < height);

    // Two blocks that look the same keep a measurement each.
    let mut same = Sheet::new(typesetter(), 720.0);
    same.set_blocks(page(&["aynı", "aynı"]));
    same.set_blocks(page(&["aynı", "aynı", "aynı"]));
    assert_eq!(same.measured(), 3);
}

#[test]
fn a_new_width_measures_every_block() {
    let mut sheet = Sheet::new(typesetter(), 720.0);
    sheet.set_blocks(page(&["bir", "iki"]));
    sheet.set_width(720.2);
    assert_eq!(sheet.measured(), 2);
    sheet.set_width(400.0);
    assert_eq!((sheet.measured(), sheet.width()), (4, 400.0));
}

#[test]
fn a_view_shows_only_the_blocks_it_crosses() {
    let mut sheet = Sheet::new(typesetter(), 720.0);
    sheet.set_blocks(blocks(&long_page(10_000)));
    let all = sheet.len();
    let shown = sheet.visible(0.0, 800.0);
    assert_eq!(shown.start, 0);
    assert!(shown.len() < 8, "{shown:?} of {all}");
    let middle = sheet.top(60);
    let shown = sheet.visible(middle + 1.0, 800.0);
    assert!(shown.contains(&60) && shown.len() < 8, "{shown:?}");
    for index in shown.clone() {
        let top = sheet.top(index);
        assert!(top <= middle + 801.0 && top + sheet.laid(index).height >= middle + 1.0);
    }
    assert!(sheet.visible(sheet.height() + 10.0, 800.0).is_empty());
}

#[test]
fn blocks_stack_with_the_larger_space_between_them() {
    let mut sheet = Sheet::new(typesetter(), 720.0);
    let root = vec![
        paragraph("üst"),
        crate::fixtures::element(
            crate::document::Kind::Heading,
            vec![crate::fixtures::text("Başlık")],
        ),
        paragraph("alt"),
    ];
    sheet.set_blocks(blocks(&root));
    assert_eq!(sheet.top(0), 0.0);
    assert_eq!(sheet.top(1), sheet.laid(0).height + 24.0);
    assert_eq!(sheet.top(2), sheet.top(1) + sheet.laid(1).height + 8.0);
    assert_eq!(sheet.block_at(0.0, sheet.top(1) - 1.0), 0);
    assert_eq!(sheet.block_at(0.0, sheet.top(1) + 1.0), 1);
    assert_eq!(sheet.block_at(0.0, -50.0), 0);
    assert_eq!(sheet.block_at(0.0, 1e6), 2);
}

/// Typing into a 10,000 word page: each key changes the document, the page is read again and
/// only the block typed into is measured again. `examples/typing.rs` times the same loop.
#[test]
fn typing_into_a_long_page_measures_one_block_per_key() {
    use yrs::{GetString, Text as _, Transact, XmlFragment, XmlOut};

    let page = crate::document::Page::new();
    page.append(&long_page(10_000));
    let mut sheet = Sheet::new(typesetter(), 720.0);
    sheet.set_blocks(blocks(&page.read()));
    let start = sheet.measured();
    let root = page
        .doc()
        .get_or_insert_xml_fragment(crate::document::PAGE_FIELD);
    for (count, letter) in "merhaba dünya, İyi akşamlar 👋".chars().enumerate() {
        {
            let mut txn = page.doc().transact_mut();
            let Some(XmlOut::Element(paragraph)) = root.get(&txn, 60) else {
                panic!("paragraph 60");
            };
            let Some(XmlOut::Text(text)) = paragraph.get(&txn, 0) else {
                panic!("its text");
            };
            let end = text.get_string(&txn).encode_utf16().count() as u32;
            text.insert(&mut txn, end, letter.encode_utf8(&mut [0; 4]));
        }
        sheet.set_blocks(blocks(&page.read()));
        assert_eq!(sheet.measured(), start + count + 1);
    }
    assert!(sheet.block(60).text.ends_with("İyi akşamlar 👋"));
}
