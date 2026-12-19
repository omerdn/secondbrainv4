//! The bridge between the phone's keyboard and the page (ADR-0035, T8.6.8).
//!
//! On Android and iOS the keyboard, its suggestions and autocorrect write into a hidden text
//! field that holds only the focused block's plain text. The field's text, the part still being
//! composed and the cursor are always read together as one [`Mirror`]; [`edit`] turns the
//! difference between two mirrors into one change of the page. Offsets are taken relative to
//! the field's cursor, so a change someone else makes in the same block meanwhile does not shift
//! them.

/// The focused block as the field holds it, with the composed part at the cursor.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Mirror {
    pub text: String,
    pub anchor: usize,
    pub cursor: usize,
}

impl Mirror {
    /// The field's state as Slint gives it: committed text, the composed part (not in `text`
    /// yet, at the cursor), anchor and cursor as byte offsets.
    #[must_use]
    pub fn read(text: &str, composed: &str, anchor: i32, cursor: i32) -> Self {
        let fit = |offset: i32| {
            let mut offset = usize::try_from(offset).unwrap_or(0).min(text.len());
            while !text.is_char_boundary(offset) {
                offset -= 1;
            }
            offset
        };
        let (anchor, cursor) = (fit(anchor), fit(cursor));
        if composed.is_empty() {
            return Self {
                text: text.to_owned(),
                anchor,
                cursor,
            };
        }
        let end = cursor + composed.len();
        Self {
            text: format!("{}{composed}{}", &text[..cursor], &text[cursor..]),
            anchor: end,
            cursor: end,
        }
    }
}

/// What a change of the field does, in offsets relative to the old field's cursor.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Edit {
    /// Nothing changed.
    None,
    /// The text from `from` to `to` (relative to the old cursor) became `with`.
    Replace {
        from: isize,
        to: isize,
        with: String,
    },
    /// Only the selection moved: anchor and cursor, relative to the old cursor.
    Select { anchor: isize, cursor: isize },
}

fn relative(offset: usize, cursor: usize) -> isize {
    isize::try_from(offset).unwrap_or(isize::MAX) - isize::try_from(cursor).unwrap_or(isize::MAX)
}

/// The change from `old` to `new`. What follows the new cursor is taken as unchanged when the
/// old text ends with it; before it, the common start is unchanged.
#[must_use]
pub fn edit(old: &Mirror, new: &Mirror) -> Edit {
    if old == new {
        return Edit::None;
    }
    if old.text == new.text {
        return Edit::Select {
            anchor: relative(new.anchor, old.cursor),
            cursor: relative(new.cursor, old.cursor),
        };
    }
    let after = &new.text[new.cursor.min(new.text.len())..];
    let suffix = if old.text.ends_with(after) {
        after.len()
    } else {
        common_suffix(&old.text, &new.text)
    };
    let room = (old.text.len() - suffix).min(new.text.len() - suffix);
    let mut prefix = old
        .text
        .bytes()
        .zip(new.text.bytes())
        .take(room)
        .take_while(|(a, b)| a == b)
        .count();
    while !old.text.is_char_boundary(prefix) || !new.text.is_char_boundary(prefix) {
        prefix -= 1;
    }
    Edit::Replace {
        from: relative(prefix, old.cursor),
        to: relative(old.text.len() - suffix, old.cursor),
        with: new.text[prefix..new.text.len() - suffix].to_owned(),
    }
}

fn common_suffix(a: &str, b: &str) -> usize {
    let mut length = a
        .bytes()
        .rev()
        .zip(b.bytes().rev())
        .take_while(|(x, y)| x == y)
        .count()
        .min(a.len())
        .min(b.len());
    while !a.is_char_boundary(a.len() - length) || !b.is_char_boundary(b.len() - length) {
        length -= 1;
    }
    length
}

/// `offset` moved by `by`, kept within `0..=len` and on a character boundary of `text`.
#[must_use]
pub fn shifted(text: &str, offset: usize, by: isize) -> usize {
    let moved = isize::try_from(offset)
        .unwrap_or(isize::MAX)
        .saturating_add(by);
    let mut at = usize::try_from(moved.max(0)).unwrap_or(0).min(text.len());
    while !text.is_char_boundary(at) {
        at -= 1;
    }
    at
}

#[cfg(test)]
mod tests;
