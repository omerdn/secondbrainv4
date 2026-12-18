use proptest::prelude::*;
use unicode_segmentation::UnicodeSegmentation;

use super::*;
use crate::blocks::blocks;
use crate::document::Kind;
use crate::fixtures::{element, paragraph, sheet, typesetter};

const HEIGHT: f32 = 600.0;

fn moved(sheet: &Sheet, keys: Keys, from: Point, press: Press) -> Selection {
    let mut selection = Selection::caret(from);
    let action = action(keys, press).expect("a caret key");
    selection.apply(sheet, keys, action, HEIGHT);
    selection
}

fn with(key: Key, modifiers: &str) -> Press {
    Press {
        key,
        shift: modifiers.contains("shift"),
        alt: modifiers.contains("alt"),
        control: modifiers.contains("ctrl"),
        meta: modifiers.contains("cmd"),
    }
}

/// Every place `Right` stops at in one block, from its start.
fn stops(text: &str) -> Vec<usize> {
    let sheet = sheet(&[text], 2000.0);
    let mut point = Point::new(0, 0);
    let mut out = vec![0];
    loop {
        let next = moved(&sheet, Keys::Other, point, Press::plain(Key::Right)).focus;
        if next == point {
            return out;
        }
        out.push(next.offset);
        point = next;
    }
}

#[test]
fn the_caret_steps_over_whole_characters() {
    // Turkish letters are two bytes each but one step.
    assert_eq!(stops("İğŞ"), vec![0, 2, 4, 6]);
    // A letter with a combining accent.
    assert_eq!(stops("e\u{301}a"), vec![0, 3, 4]);
    // An emoji with a skin tone, a family joined by ZWJ, a flag.
    let family = "👨\u{200d}👩\u{200d}👧";
    let text = format!("a👍🏽{family}🇹🇷b");
    let stops = stops(&text);
    assert_eq!(
        stops,
        vec![0, 1, 9, 9 + family.len(), 17 + family.len(), text.len()]
    );
    // And back again.
    let sheet = sheet(&[&text], 2000.0);
    let mut point = Point::new(0, text.len());
    let mut back = vec![point.offset];
    while point.offset > 0 {
        point = moved(&sheet, Keys::Other, point, Press::plain(Key::Left)).focus;
        back.push(point.offset);
    }
    back.reverse();
    assert_eq!(back, stops);
}

#[test]
fn left_and_right_cross_into_the_next_text_block() {
    let root = vec![
        paragraph("üst"),
        element(Kind::Table, vec![]),
        paragraph("alt"),
    ];
    let mut sheet = Sheet::new(typesetter(), 600.0);
    sheet.set_blocks(blocks(&root));
    let end = Point::new(0, "üst".len());
    assert_eq!(
        moved(&sheet, Keys::Other, end, Press::plain(Key::Right)).focus,
        Point::new(2, 0)
    );
    assert_eq!(
        moved(
            &sheet,
            Keys::Other,
            Point::new(2, 0),
            Press::plain(Key::Left)
        )
        .focus,
        end
    );
    // At the page's ends the caret stays.
    let start = Point::new(0, 0);
    assert_eq!(
        moved(&sheet, Keys::Other, start, Press::plain(Key::Left)).focus,
        start
    );
    let last = Point::new(2, 3);
    assert_eq!(
        moved(&sheet, Keys::Other, last, Press::plain(Key::Right)).focus,
        last
    );
    // Up and down step over the table too.
    assert_eq!(
        moved(&sheet, Keys::Other, start, Press::plain(Key::Down))
            .focus
            .block,
        2
    );
}

#[test]
fn word_jumps_follow_the_platform() {
    let text = "Merhaba, güzel dünya";
    let sheet = sheet(&[text], 2000.0);
    let at = |offset| Point::new(0, offset);
    let apple = |from, key, modifiers| {
        moved(&sheet, Keys::Apple, at(from), with(key, modifiers))
            .focus
            .offset
    };
    let other = |from, key, modifiers| {
        moved(&sheet, Keys::Other, at(from), with(key, modifiers))
            .focus
            .offset
    };
    let güzel = text.find("güzel").unwrap();
    let dünya = text.find("dünya").unwrap();
    // ⌥→ goes to the word's end, Ctrl+→ to the next word's start.
    assert_eq!(apple(0, Key::Right, "alt"), 7);
    assert_eq!(apple(7, Key::Right, "alt"), güzel + "güzel".len());
    assert_eq!(other(0, Key::Right, "ctrl"), 7);
    assert_eq!(other(7, Key::Right, "ctrl"), güzel);
    assert_eq!(other(güzel, Key::Right, "ctrl"), dünya);
    assert_eq!(other(dünya, Key::Right, "ctrl"), text.len());
    // Back to the word's start on both.
    assert_eq!(apple(text.len(), Key::Left, "alt"), dünya);
    assert_eq!(other(dünya, Key::Left, "ctrl"), güzel);
    assert_eq!(other(güzel - 1, Key::Left, "ctrl"), 0);
    assert_eq!(apple(güzel + "gü".len(), Key::Left, "alt"), güzel);
    // Ctrl on Apple and ⌥ elsewhere are not word jumps.
    assert_eq!(apple(0, Key::Right, "ctrl"), 1);
}

#[test]
fn line_jumps_follow_the_platform() {
    let long = "Bugün öğleden sonra çalışma odasında defterin ilk sayfasını yazdım; yarın \
        İstanbul'a gidip ağaçların altında bir süre dinleneceğim ve sonra eve döneceğim.";
    let sheet = sheet(&["üst", long, "alt"], 260.0);
    let laid = sheet.laid(1);
    let second_line = laid.line_away(0, 1, 0.0).unwrap();
    let inside = Point::new(1, second_line + 3);
    let line = laid.line_ends(inside.offset);
    assert!(line.start == second_line && line.end < long.len());
    for (keys, start, end) in [
        (Keys::Apple, with(Key::Left, "cmd"), with(Key::Right, "cmd")),
        (
            Keys::Apple,
            with(Key::Char('a'), "ctrl"),
            with(Key::Char('e'), "ctrl"),
        ),
        (Keys::Other, with(Key::Home, ""), with(Key::End, "")),
        (Keys::Apple, with(Key::Home, ""), with(Key::End, "")),
    ] {
        assert_eq!(
            moved(&sheet, keys, inside, start).focus,
            Point::new(1, line.start)
        );
        assert_eq!(
            moved(&sheet, keys, inside, end).focus,
            Point::new(1, line.end)
        );
    }
    let page_start = Point::new(0, 0);
    let page_end = Point::new(2, 3);
    for (keys, start, end) in [
        (Keys::Apple, with(Key::Up, "cmd"), with(Key::Down, "cmd")),
        (Keys::Other, with(Key::Home, "ctrl"), with(Key::End, "ctrl")),
    ] {
        assert_eq!(moved(&sheet, keys, inside, start).focus, page_start);
        assert_eq!(moved(&sheet, keys, inside, end).focus, page_end);
    }
}

#[test]
fn up_and_down_keep_the_column() {
    let sheet = sheet(
        &["kısa", "çok daha uzun bir satır burada", "orta uzunlukta"],
        2000.0,
    );
    let mut selection = Selection::caret(Point::new(1, 20));
    let x = sheet.laid(1).caret(20).x;
    let down = |s: &mut Selection| {
        s.apply(
            &sheet,
            Keys::Other,
            action(Keys::Other, Press::plain(Key::Down)).unwrap(),
            HEIGHT,
        );
    };
    let up = |s: &mut Selection| {
        s.apply(
            &sheet,
            Keys::Other,
            action(Keys::Other, Press::plain(Key::Up)).unwrap(),
            HEIGHT,
        );
    };
    down(&mut selection);
    assert_eq!(selection.focus, Point::new(2, "orta uzunlukta".len()));
    up(&mut selection);
    up(&mut selection);
    assert_eq!(selection.focus, Point::new(0, "kısa".len()));
    // Back on the long line the column is the one it started from.
    down(&mut selection);
    assert_eq!(selection.focus.block, 1);
    assert!((sheet.laid(1).caret(selection.focus.offset).x - x).abs() < 8.0);
    // Past the first line the caret goes to the page's start, past the last to its end.
    up(&mut selection);
    up(&mut selection);
    assert_eq!(selection.focus, Point::new(0, 0));
}

#[test]
fn page_keys_move_by_a_view() {
    let paragraphs: Vec<String> = (0..60).map(|n| format!("satır {n}")).collect();
    let texts: Vec<&str> = paragraphs.iter().map(String::as_str).collect();
    let sheet = sheet(&texts, 600.0);
    let down = moved(
        &sheet,
        Keys::Other,
        Point::new(0, 0),
        Press::plain(Key::PageDown),
    )
    .focus;
    let y = sheet.top(down.block);
    assert!((y - HEIGHT).abs() < 60.0, "{y}");
    let up = moved(&sheet, Keys::Other, down, Press::plain(Key::PageUp)).focus;
    assert_eq!(up.block, 0);
    let end = moved(
        &sheet,
        Keys::Other,
        Point::new(59, 0),
        Press::plain(Key::PageDown),
    )
    .focus;
    assert_eq!(end, Point::new(59, "satır 59".len()));
}

#[test]
fn shift_selects_and_a_plain_arrow_closes_the_selection() {
    let sheet = sheet(&["birinci", "ikinci"], 600.0);
    let mut selection = Selection::caret(Point::new(0, 3));
    let go = |s: &mut Selection, press| {
        s.apply(
            &sheet,
            Keys::Apple,
            action(Keys::Apple, press).unwrap(),
            HEIGHT,
        )
    };
    go(&mut selection, with(Key::Right, "shift alt"));
    go(&mut selection, with(Key::Down, "shift"));
    assert_eq!(selection.anchor, Point::new(0, 3));
    assert_eq!(selection.focus.block, 1);
    assert_eq!(selection.range_in(&sheet, 0), Some(3.."birinci".len()));
    assert_eq!(
        selection.range_in(&sheet, 1),
        Some(0..selection.focus.offset)
    );
    let mut closed = selection;
    go(&mut closed, Press::plain(Key::Left));
    assert_eq!(closed, Selection::caret(Point::new(0, 3)));
    let mut closed = selection;
    go(&mut closed, Press::plain(Key::Right));
    assert_eq!(closed, Selection::caret(selection.focus));
    // Selecting backwards orders the ends.
    let back = Selection::new(Point::new(1, 2), Point::new(0, 1));
    assert_eq!(back.ordered(), (Point::new(0, 1), Point::new(1, 2)));
    assert_eq!(back.range_in(&sheet, 1), Some(0..2));
}

#[test]
fn select_all_uses_the_command_key() {
    let sheet = sheet(&["bir", "iki"], 600.0);
    let all = Selection::new(Point::new(0, 0), Point::new(1, 3));
    for (keys, press) in [
        (Keys::Apple, with(Key::Char('a'), "cmd")),
        (Keys::Other, with(Key::Char('A'), "ctrl shift")),
    ] {
        assert_eq!(action(keys, press), Some(Action::SelectAll));
        let mut selection = Selection::caret(Point::new(1, 1));
        selection.apply(&sheet, keys, Action::SelectAll, HEIGHT);
        assert_eq!(selection, all);
    }
    // Ctrl+A on Apple systems goes to the line's start; letters are not caret keys.
    assert_eq!(
        action(Keys::Apple, with(Key::Char('a'), "ctrl")),
        Some(Action::Move {
            motion: Motion::LineStart,
            extend: false
        })
    );
    assert_eq!(action(Keys::Other, Press::plain(Key::Char('a'))), None);
    assert_eq!(action(Keys::Apple, with(Key::Char('x'), "cmd")), None);
}

#[test]
fn the_pointer_places_drags_and_selects_words() {
    let sheet = sheet(&["ilk paragraf", "ikinci paragraf burada"], 600.0);
    let laid = sheet.laid(1);
    let top = sheet.top(1);
    let at = |offset: usize| {
        let caret = laid.caret(offset);
        (caret.x + 0.5, top + caret.y + caret.height / 2.0)
    };
    let mut selection = Selection::default();
    let (x, y) = at(7);
    selection.press(&sheet, x, y, false);
    assert_eq!(selection, Selection::caret(Point::new(1, 7)));
    let (x, y) = at(15);
    selection.drag(&sheet, x, y);
    assert_eq!(selection.ordered(), (Point::new(1, 7), Point::new(1, 15)));
    // Shift and a press in the first block extends backwards.
    selection.press(&sheet, 0.0, 5.0, true);
    assert_eq!(selection.focus, Point::new(0, 0));
    assert_eq!(selection.anchor, Point::new(1, 7));
    // Below the last block: its end; a double click: the word.
    selection.press(&sheet, 590.0, sheet.height() + 200.0, false);
    assert_eq!(
        selection.focus,
        Point::new(1, "ikinci paragraf burada".len())
    );
    let (x, y) = at(9);
    selection.word(&sheet, x, y);
    assert_eq!(selection.ordered(), (Point::new(1, 7), Point::new(1, 15)));
}

#[test]
fn a_selection_stays_on_the_sheet_when_blocks_go() {
    let mut sheet = sheet(&["uzun bir paragraf", "ikinci"], 600.0);
    let mut selection = Selection::new(Point::new(0, 2), Point::new(1, 6));
    sheet.set_blocks(crate::fixtures::page(&["ağ"]));
    selection.clamp(&sheet);
    // Offset 2 is inside "ğ" now: the character's start.
    assert_eq!(
        selection.ordered(),
        (Point::new(0, 1), Point::new(0, "ağ".len()))
    );
}

fn text_strategy() -> impl Strategy<Value = String> {
    let pieces = prop::sample::select(vec![
        "a",
        "İ",
        "ğ",
        "ş",
        " ",
        ", ",
        "e\u{301}",
        "👍🏽",
        "👨\u{200d}👩\u{200d}👧",
        "🇹🇷",
        "\n",
        "kelime",
    ]);
    prop::collection::vec(pieces, 0..24).prop_map(|pieces| pieces.concat())
}

fn key_strategy() -> impl Strategy<Value = Press> {
    let keys = prop::sample::select(vec![
        Key::Left,
        Key::Right,
        Key::Up,
        Key::Down,
        Key::Home,
        Key::End,
        Key::PageUp,
        Key::PageDown,
    ]);
    (keys, any::<[bool; 4]>()).prop_map(|(key, [shift, alt, control, meta])| Press {
        key,
        shift,
        alt,
        control,
        meta,
    })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    /// Whatever keys are pressed, the caret stands between whole characters of a text block.
    #[test]
    fn the_caret_never_lands_inside_a_character(
        texts in prop::collection::vec(text_strategy(), 1..5),
        presses in prop::collection::vec(key_strategy(), 1..40),
        apple in any::<bool>(),
    ) {
        let keys = if apple { Keys::Apple } else { Keys::Other };
        let refs: Vec<&str> = texts.iter().map(String::as_str).collect();
        let sheet = sheet(&refs, 180.0);
        let mut selection = Selection::caret(Point::new(0, 0));
        for press in presses {
            if let Some(action) = action(keys, press) {
                selection.apply(&sheet, keys, action, 120.0);
            }
            for point in [selection.anchor, selection.focus] {
                let text = &sheet.block(point.block).text;
                let boundaries: Vec<usize> = text
                    .grapheme_indices(true)
                    .map(|(offset, _)| offset)
                    .chain([text.len()])
                    .collect();
                prop_assert!(boundaries.contains(&point.offset), "{point:?} in {text:?}");
            }
        }
    }
}
