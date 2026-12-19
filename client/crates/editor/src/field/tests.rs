//! ADR-0035: keyboard input, suggestions and autocorrect become one change each; the composed
//! part counts as text; Turkish letters are never split.

use super::*;

fn at(text: &str, cursor: usize) -> Mirror {
    Mirror {
        text: text.to_owned(),
        anchor: cursor,
        cursor,
    }
}

#[test]
fn typing_and_deleting_are_replacements_at_the_cursor() {
    assert_eq!(
        edit(&at("bir", 3), &at("bira", 4)),
        Edit::Replace {
            from: 0,
            to: 0,
            with: "a".to_owned()
        }
    );
    assert_eq!(
        edit(&at("şeker", 6), &at("şeke", 5)),
        Edit::Replace {
            from: -1,
            to: 0,
            with: String::new()
        }
    );
    // Typing in the middle: what follows the cursor stays.
    assert_eq!(
        edit(&at("ab", 1), &at("açb", 3)),
        Edit::Replace {
            from: 0,
            to: 0,
            with: "ç".to_owned()
        }
    );
    assert_eq!(edit(&at("a", 1), &at("a", 1)), Edit::None);
}

#[test]
fn autocorrect_replaces_the_word_before_the_cursor() {
    // "gelicem " → "geleceğim ": the keyboard swaps the whole word.
    let old = at("yarın gelicem ", "yarın gelicem ".len());
    let new = at("yarın geleceğim ", "yarın geleceğim ".len());
    let Edit::Replace { from, to, with } = edit(&old, &new) else {
        panic!()
    };
    let start = shifted(&old.text, old.cursor, from);
    let end = shifted(&old.text, old.cursor, to);
    // From the first letter that differs up to the cursor.
    assert_eq!(&old.text[start..end], "icem ");
    assert_eq!(with, "eceğim ");
}

#[test]
fn the_composed_part_is_text_at_the_cursor() {
    let mirror = Mirror::read("iyi ", "gün", 4, 4);
    assert_eq!(mirror, at("iyi gün", "iyi gün".len()));
    // A suggestion taken: the composed word is committed and a space follows.
    let taken = Mirror::read("iyi günler ", "", 15, 15);
    let Edit::Replace { from, to, with } = edit(&mirror, &taken) else {
        panic!()
    };
    assert_eq!((from, to, with.as_str()), (0, 0, "ler "));
}

#[test]
fn moving_the_cursor_only_selects() {
    assert_eq!(
        edit(
            &at("merhaba", 7),
            &Mirror {
                text: "merhaba".to_owned(),
                anchor: 0,
                cursor: 3
            }
        ),
        Edit::Select {
            anchor: -7,
            cursor: -4
        }
    );
}

#[test]
fn offsets_from_the_field_stay_on_letters() {
    // Slint may give an offset inside "ş" while the field changes.
    let mirror = Mirror::read("aşk", "", 2, 2);
    assert_eq!(mirror.cursor, 1);
    assert_eq!(shifted("aşk", 2, 0), 1);
    assert_eq!(shifted("aşk", 0, -5), 0);
    assert_eq!(shifted("aşk", 4, 9), 4);
}

proptest::proptest! {
    /// Applying the edit to the old text gives the new text, whatever changed.
    #[test]
    fn an_edit_turns_the_old_text_into_the_new(
        old in "[a-zçğıöşü ]{0,12}",
        new in "[a-zçğıöşü ]{0,12}",
        old_cursor in 0_usize..14,
        new_cursor in 0_usize..14,
    ) {
        let old = Mirror::read(&old, "", old_cursor as i32, old_cursor as i32);
        let new = Mirror::read(&new, "", new_cursor as i32, new_cursor as i32);
        match edit(&old, &new) {
            Edit::Replace { from, to, with } => {
                let start = shifted(&old.text, old.cursor, from);
                let end = shifted(&old.text, old.cursor, to);
                let result = format!("{}{with}{}", &old.text[..start], &old.text[end..]);
                proptest::prop_assert_eq!(result, new.text);
            }
            Edit::Select { .. } | Edit::None => proptest::prop_assert_eq!(&old.text, &new.text),
        }
    }
}
