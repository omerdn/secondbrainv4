//! `Y4`: tables are made, edited and walked through; a table is not made inside a table; text
//! in a cell wraps and the table stays inside the page.

use crate::blocks::blocks;
use crate::caret::{Action, Keys, Motion, Point, Selection};
use crate::commands::Command;
use crate::fixtures::{Session, li, p, table, td, th, tr, typesetter, ul};
use crate::sheet::Sheet;

/// A page with a paragraph, a 2×2 table with a header row and a paragraph.
fn two_by_two() -> Session {
    Session::new(vec![
        p("önce"),
        table(vec![
            tr(vec![th(vec![p("A")]), th(vec![p("B")])]),
            tr(vec![td(vec![p("c")]), td(vec![p("d")])]),
        ]),
        p("sonra"),
    ])
}

#[test]
fn cells_are_text_blocks_row_by_row() {
    let session = two_by_two();
    let texts: Vec<_> = session.blocks.iter().map(|b| b.text.as_str()).collect();
    assert_eq!(texts, ["önce", "A", "B", "c", "d", "sonra"]);
    let cells: Vec<_> = session.blocks[1..5]
        .iter()
        .map(|b| {
            let cell = b.cell.as_ref().unwrap();
            (cell.row, cell.column, cell.header, cell.columns)
        })
        .collect();
    assert_eq!(
        cells,
        [
            (0, 0, true, 2),
            (0, 1, true, 2),
            (1, 0, false, 2),
            (1, 1, false, 2)
        ]
    );
    assert!(session.blocks[0].cell.is_none());
}

#[test]
fn a_table_is_made_at_the_caret_with_a_header_row() {
    let mut session = Session::new(vec![p("ab")]);
    session.caret(0, 1).press(Command::Table);
    assert_eq!(
        session.show(),
        "p\"a\" table[tr[th[p\"\"] th[p\"\"] th[p\"\"]] tr[td[p\"\"] td[p\"\"] td[p\"\"]] \
         tr[td[p\"\"] td[p\"\"] td[p\"\"]]] p\"b\""
    );
    // The caret is in the first cell; typing goes there.
    session.typing("Ad");
    assert_eq!(session.at(), ("Ad".to_owned(), 2));
    assert!(session.blocks[session.selection.focus.block].cell.is_some());
}

#[test]
fn a_table_takes_an_empty_paragraph_and_gets_one_after_it() {
    let mut session = Session::new(vec![p("x"), p("")]);
    session.caret(1, 0).press(Command::Table);
    let shown = session.show();
    assert!(shown.starts_with("p\"x\" table["), "{shown}");
    assert!(shown.ends_with("] p\"\""), "{shown}");
}

#[test]
fn a_new_cell_has_the_attributes_the_web_editor_writes() {
    let mut session = Session::new(vec![p("")]);
    session.caret(0, 0).press(Command::Table);
    let cell = crate::tree::element(session.editor.tree(), &[0, 1, 0]).unwrap();
    assert_eq!(cell.number_attribute("colspan"), Some(1.0));
    assert_eq!(cell.number_attribute("rowspan"), Some(1.0));
    assert_eq!(cell.attributes.get("colwidth"), None);
}

#[test]
fn no_table_inside_a_table() {
    let mut session = two_by_two();
    session.after("c");
    let before = session.show();
    assert!(session.run(Command::Table));
    assert_eq!(session.show(), before);
    // Nor with a selection that ends in a table.
    session.select((0, 0), (3, 1));
    session.run(Command::Table);
    assert_eq!(session.show(), before);
}

#[test]
fn a_table_inside_a_cell_from_elsewhere_is_not_read_as_cells() {
    let tree = vec![table(vec![tr(vec![td(vec![
        p("dış"),
        table(vec![tr(vec![td(vec![p("iç")])])]),
    ])])])];
    let read = blocks(&tree);
    assert_eq!(read.len(), 2);
    assert_eq!(read[0].text, "dış");
    assert!(!read[1].is_text());
}

#[test]
fn rows_and_columns_are_added_after_the_caret() {
    let mut session = two_by_two();
    session.after("A").press(Command::AddColumn);
    assert_eq!(
        session.show(),
        "p\"önce\" table[tr[th[p\"A\"] th[p\"\"] th[p\"B\"]] tr[td[p\"c\"] td[p\"\"] td[p\"d\"]]] \
         p\"sonra\""
    );
    session.after("c").press(Command::AddRow);
    assert_eq!(
        session.show(),
        "p\"önce\" table[tr[th[p\"A\"] th[p\"\"] th[p\"B\"]] tr[td[p\"c\"] td[p\"\"] td[p\"d\"]] \
         tr[td[p\"\"] td[p\"\"] td[p\"\"]]] p\"sonra\""
    );
    // The caret is in the new row.
    let cell = session.blocks[session.selection.focus.block]
        .cell
        .clone()
        .unwrap();
    assert_eq!((cell.row, cell.column), (2, 0));
}

#[test]
fn rows_columns_and_the_table_are_deleted() {
    let mut session = two_by_two();
    session.after("d").press(Command::DeleteColumn);
    assert_eq!(
        session.show(),
        "p\"önce\" table[tr[th[p\"A\"]] tr[td[p\"c\"]]] p\"sonra\""
    );
    assert_eq!(session.at(), ("c".to_owned(), 0));
    session.press(Command::DeleteRow);
    assert_eq!(session.show(), "p\"önce\" table[tr[th[p\"A\"]]] p\"sonra\"");
    // The last row takes the table with it; the caret goes after it.
    session.press(Command::DeleteRow);
    assert_eq!(session.show(), "p\"önce\" p\"sonra\"");
    assert_eq!(session.at(), ("sonra".to_owned(), 0));
}

#[test]
fn deleting_the_only_table_leaves_a_page_to_type_in() {
    let mut session = Session::new(vec![table(vec![tr(vec![td(vec![p("x")])])])]);
    session.caret(0, 0).press(Command::DeleteTable);
    assert_eq!(session.show(), "p\"\"");
}

#[test]
fn a_wide_cell_grows_and_narrows_instead_of_a_new_cell() {
    let wide = {
        let mut cell = crate::document::Element::new(crate::document::Kind::TableCell);
        cell.attributes
            .insert("colspan".to_owned(), crate::commands::number(2));
        cell.children = vec![p("geniş")];
        crate::document::Node::Element(cell)
    };
    let mut session = Session::new(vec![table(vec![
        tr(vec![td(vec![p("a")]), td(vec![p("b")])]),
        tr(vec![wide]),
    ])]);
    session.after("a").press(Command::AddColumn);
    let span = |session: &Session| {
        crate::tree::element(session.editor.tree(), &[0, 1, 0])
            .unwrap()
            .number_attribute("colspan")
    };
    assert_eq!(span(&session), Some(3.0));
    assert_eq!(session.blocks[2].cell.as_ref().unwrap().columns, 3);
    session.after("a").press(Command::DeleteColumn);
    assert_eq!(span(&session), Some(2.0));
}

#[test]
fn table_commands_do_nothing_outside_tables() {
    let mut session = Session::new(vec![p("x")]);
    session.caret(0, 0);
    for command in [
        Command::AddRow,
        Command::AddColumn,
        Command::DeleteRow,
        Command::DeleteColumn,
        Command::DeleteTable,
    ] {
        session.press(command);
        assert_eq!(session.show(), "p\"x\"");
    }
}

#[test]
fn tab_selects_the_next_cell_and_adds_a_row_at_the_end() {
    let mut session = two_by_two();
    session.after("A").press(Command::Indent);
    assert_eq!(
        session.selection,
        Selection::new(Point::new(2, 0), Point::new(2, 1))
    );
    session.press(Command::Outdent);
    assert_eq!(
        session.selection,
        Selection::new(Point::new(1, 0), Point::new(1, 1))
    );
    // Shift+Tab in the first cell stays.
    session.press(Command::Outdent);
    assert_eq!(session.selection.focus.block, 1);
    session.after("d").press(Command::Indent);
    assert_eq!(session.editor.tree().len(), 3);
    let cell = session.blocks[session.selection.focus.block]
        .cell
        .clone()
        .unwrap();
    assert_eq!((cell.row, cell.column), (2, 0));
}

#[test]
fn tab_in_a_list_inside_a_cell_indents_it() {
    let mut session = Session::new(vec![table(vec![tr(vec![td(vec![ul(vec![
        li(vec![p("bir")]),
        li(vec![p("iki")]),
    ])])])])]);
    session.after("iki").press(Command::Indent);
    assert_eq!(
        session.show(),
        "table[tr[td[ul[li[p\"bir\" ul[li[p\"iki\"]]]]]]]"
    );
}

#[test]
fn backspace_and_delete_stop_at_cell_edges() {
    let mut session = two_by_two();
    let before = session.show();
    session.caret(2, 0).backspace();
    assert_eq!(session.show(), before);
    session.after("A").delete(true);
    assert_eq!(session.show(), before);
    // Nor do the paragraphs around the table join it.
    session.caret(5, 0).backspace();
    assert_eq!(session.show(), before);
    session.after("önce").delete(true);
    assert_eq!(session.show(), before);
}

#[test]
fn enter_in_a_cell_splits_the_paragraph_in_it() {
    let mut session = two_by_two();
    session.after("c").press(Command::Enter).typing("e");
    assert_eq!(
        session.show(),
        "p\"önce\" table[tr[th[p\"A\"] th[p\"B\"]] tr[td[p\"c\" p\"e\"] td[p\"d\"]]] p\"sonra\""
    );
}

#[test]
fn a_selection_across_cells_takes_only_their_text() {
    let mut session = Session::new(vec![
        p("önce"),
        table(vec![tr(vec![td(vec![p("abc")]), td(vec![p("def")])])]),
    ]);
    session.select((1, 1), (2, 2)).typing("X");
    assert_eq!(
        session.show(),
        "p\"önce\" table[tr[td[p\"aX\"] td[p\"f\"]]]"
    );
    // From outside the table into it.
    session.select((0, 3), (2, 1));
    session.delete(false);
    assert_eq!(session.show(), "p\"ön\" table[tr[td[p\"\"] td[p\"\"]]]");
}

#[test]
fn lists_and_quotes_do_not_take_several_cells() {
    let mut session = two_by_two();
    let before = session.show();
    session.select((3, 0), (4, 1));
    session.press(Command::List(crate::document::Kind::BulletList));
    session.press(Command::Quote);
    assert_eq!(session.show(), before);
    // In one cell they do.
    session.caret(3, 0).press(Command::Quote);
    assert!(
        session.show().contains("td[q[p\"c\"]]"),
        "{}",
        session.show()
    );
}

fn laid_out(session: &Session, width: f32) -> Sheet {
    let mut sheet = Sheet::new(typesetter(), width);
    sheet.set_blocks(session.blocks.clone());
    sheet
}

#[test]
fn cells_stand_side_by_side_and_rows_are_as_high_as_their_highest_cell() {
    let long = "çok uzun bir hücre metni ".repeat(8);
    let session = Session::new(vec![
        p("önce"),
        table(vec![
            tr(vec![th(vec![p("A")]), th(vec![p("B")])]),
            tr(vec![td(vec![p(long.trim())]), td(vec![p("d")])]),
        ]),
        p("sonra"),
    ]);
    let sheet = laid_out(&session, 600.0);
    // A and B share a row top; c is lower and to the left of d.
    assert_eq!(sheet.top(1), sheet.top(2));
    assert!(sheet.laid(2).left > sheet.laid(1).left);
    assert_eq!(sheet.top(3), sheet.top(4));
    let rows = &sheet.bands()[1..3];
    assert!(rows[1].height > sheet.laid(4).height * 3.0);
    assert!(sheet.top(5) >= rows[1].top + rows[1].height);
    assert_eq!(sheet.bands().len(), 4);
}

#[test]
fn text_in_a_cell_wraps_inside_it_and_the_table_stays_in_the_page() {
    let word = "a".repeat(300);
    let session = Session::new(vec![table(vec![tr(vec![
        td(vec![p(&format!("kısa {word}"))]),
        td(vec![p("x")]),
        td(vec![p("y")]),
    ])])]);
    for width in [700.0, 320.0, 120.0] {
        let sheet = laid_out(&session, width);
        let cells = sheet.cells(0);
        assert_eq!(cells.len(), 3);
        let last = cells.last().unwrap();
        assert!(last.x + last.width <= width + 0.01, "{width}");
        let first = &cells[0];
        for piece in &sheet.laid(0).pieces {
            assert!(
                piece.x + piece.width <= first.x + first.width + 0.5,
                "{width}: {piece:?} runs past its cell {first:?}"
            );
        }
        assert!(sheet.laid(0).pieces.len() > 1, "the long word wraps");
    }
}

#[test]
fn the_pointer_lands_in_the_cell_under_it() {
    let session = two_by_two();
    let sheet = laid_out(&session, 600.0);
    let row = &sheet.bands()[2];
    let y = row.top + row.height / 2.0;
    assert_eq!(sheet.block_at(10.0, y), 3);
    assert_eq!(sheet.block_at(590.0, y), 4);
    let point = crate::caret::point_at(&sheet, 590.0, y).unwrap();
    assert_eq!(point.block, 4);
}

fn moved(sheet: &Sheet, from: Point, motion: Motion) -> Point {
    let mut selection = Selection::caret(from);
    selection.apply(
        sheet,
        Keys::Apple,
        Action::Move {
            motion,
            extend: false,
        },
        400.0,
    );
    selection.focus
}

#[test]
fn arrows_walk_through_the_cells() {
    let session = two_by_two();
    let sheet = laid_out(&session, 600.0);
    // Down from B goes to d, the cell below it, then out of the table.
    let d = moved(&sheet, Point::new(2, 0), Motion::Down);
    assert_eq!(d.block, 4);
    assert_eq!(moved(&sheet, d, Motion::Down).block, 5);
    // Up from d goes to B, then to the paragraph above the table.
    assert_eq!(moved(&sheet, d, Motion::Up).block, 2);
    assert_eq!(moved(&sheet, Point::new(2, 0), Motion::Up).block, 0);
    // From below the table, up lands in the cell in the caret's column.
    assert_eq!(moved(&sheet, Point::new(5, 0), Motion::Up).block, 3);
    // Right at a cell's end goes to the next cell.
    assert_eq!(
        moved(&sheet, Point::new(1, 1), Motion::Right),
        Point::new(2, 0)
    );
}
