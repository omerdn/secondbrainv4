//! The caret and the selection over the page's blocks, moved by keys and by the pointer.
//!
//! - One step left or right is one character as the reader sees it (a grapheme cluster): an
//!   emoji with a skin tone or a family joined by ZWJ, a letter with a combining accent, `İ`
//!   and `ğ` are each one step, whatever their length in bytes.
//! - Shortcuts follow the platform ([`Keys`]): on Apple systems ⌥ jumps by word and ⌘ to the line's
//!   or the page's ends; elsewhere Ctrl jumps by word, Home and End go to the line's ends and
//!   Ctrl+Home/End to the page's. Shift extends the selection with every move.
//! - Up and down keep the column the caret started from, across blocks too.
//! - Blocks that are not text (rules, embedded content…) are stepped over.
//! - In a table, left and right go through the cells in reading order; up and down go to the
//!   cell above or below in the same column, and out of the table past its first or last row.

use std::ops::Range;

use unicode_segmentation::UnicodeSegmentation;

use crate::sheet::Sheet;

/// A place between two characters: the block's index on the sheet and a byte offset in its text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Point {
    pub block: usize,
    pub offset: usize,
}

impl Point {
    #[must_use]
    pub fn new(block: usize, offset: usize) -> Self {
        Self { block, offset }
    }
}

/// Which keyboard conventions apply.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Keys {
    /// macOS and iOS.
    Apple,
    /// Windows, Android.
    Other,
}

/// A key that moves the caret or selects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    PageUp,
    PageDown,
    Backspace,
    Delete,
    Enter,
    Tab,
    Char(char),
}

/// A key press with its modifiers. `meta` is ⌘ on Apple systems.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Press {
    pub key: Key,
    pub shift: bool,
    pub alt: bool,
    pub control: bool,
    pub meta: bool,
}

impl Press {
    #[must_use]
    pub fn plain(key: Key) -> Self {
        Self {
            key,
            shift: false,
            alt: false,
            control: false,
            meta: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Motion {
    Left,
    Right,
    WordLeft,
    WordRight,
    LineStart,
    LineEnd,
    Up,
    Down,
    PageUp,
    PageDown,
    PageStart,
    PageEnd,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Move { motion: Motion, extend: bool },
    SelectAll,
}

/// What a key press does under the platform's conventions; `None` when it is not a caret key.
#[must_use]
pub fn action(keys: Keys, press: Press) -> Option<Action> {
    use Motion as M;
    let extend = press.shift;
    let motion = match (keys, press.key) {
        (_, Key::Char('a' | 'A')) if command(keys, press) && !press.alt => {
            return Some(Action::SelectAll);
        }
        // The Emacs keys every text field on Apple systems knows.
        (Keys::Apple, Key::Char('a' | 'A')) if press.control => M::LineStart,
        (Keys::Apple, Key::Char('e' | 'E')) if press.control => M::LineEnd,
        (_, Key::Char(_) | Key::Backspace | Key::Delete | Key::Enter | Key::Tab) => return None,
        (Keys::Apple, Key::Left) if press.meta => M::LineStart,
        (Keys::Apple, Key::Right) if press.meta => M::LineEnd,
        (Keys::Apple, Key::Up) if press.meta => M::PageStart,
        (Keys::Apple, Key::Down) if press.meta => M::PageEnd,
        (Keys::Apple, Key::Left) if press.alt => M::WordLeft,
        (Keys::Apple, Key::Right) if press.alt => M::WordRight,
        (Keys::Apple, Key::Up) if press.alt => M::LineStart,
        (Keys::Apple, Key::Down) if press.alt => M::LineEnd,
        (Keys::Other, Key::Left) if press.control => M::WordLeft,
        (Keys::Other, Key::Right) if press.control => M::WordRight,
        (Keys::Other, Key::Home) if press.control => M::PageStart,
        (Keys::Other, Key::End) if press.control => M::PageEnd,
        (_, Key::Left) => M::Left,
        (_, Key::Right) => M::Right,
        (_, Key::Up) => M::Up,
        (_, Key::Down) => M::Down,
        (_, Key::Home) => M::LineStart,
        (_, Key::End) => M::LineEnd,
        (_, Key::PageUp) => M::PageUp,
        (_, Key::PageDown) => M::PageDown,
    };
    Some(Action::Move { motion, extend })
}

/// ⌘ on Apple systems, Ctrl elsewhere.
#[must_use]
pub fn command(keys: Keys, press: Press) -> bool {
    match keys {
        Keys::Apple => press.meta,
        Keys::Other => press.control,
    }
}

/// The caret is `focus`; a selection runs from `anchor` to `focus`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Selection {
    pub anchor: Point,
    pub focus: Point,
    /// The column up and down keep, from the page's left.
    goal: Option<f32>,
}

impl Selection {
    #[must_use]
    pub fn caret(point: Point) -> Self {
        Self {
            anchor: point,
            focus: point,
            goal: None,
        }
    }

    #[must_use]
    pub fn new(anchor: Point, focus: Point) -> Self {
        Self {
            anchor,
            focus,
            goal: None,
        }
    }

    #[must_use]
    pub fn is_collapsed(&self) -> bool {
        self.anchor == self.focus
    }

    /// Start and end, in page order.
    #[must_use]
    pub fn ordered(&self) -> (Point, Point) {
        if self.anchor <= self.focus {
            (self.anchor, self.focus)
        } else {
            (self.focus, self.anchor)
        }
    }

    /// The selected byte range of a block, if any of it is selected.
    #[must_use]
    pub fn range_in(&self, sheet: &Sheet, block: usize) -> Option<Range<usize>> {
        let (start, end) = self.ordered();
        if self.is_collapsed() || block < start.block || block > end.block {
            return None;
        }
        let from = if block == start.block {
            start.offset
        } else {
            0
        };
        let to = if block == end.block {
            end.offset
        } else {
            sheet.block(block).text.len()
        };
        Some(from..to)
    }

    /// Keeps both ends on the sheet after its blocks changed.
    pub fn clamp(&mut self, sheet: &Sheet) {
        self.anchor = clamp(sheet, self.anchor);
        self.focus = clamp(sheet, self.focus);
    }

    /// Applies a key's action under the platform's conventions; `view_height` is how far a page
    /// key moves.
    pub fn apply(&mut self, sheet: &Sheet, keys: Keys, action: Action, view_height: f32) {
        match action {
            Action::SelectAll => {
                if let (Some(first), Some(last)) = (first_text(sheet), last_text(sheet)) {
                    *self = Self::new(
                        Point::new(first, 0),
                        Point::new(last, sheet.block(last).text.len()),
                    );
                }
            }
            Action::Move { motion, extend } => {
                self.travel(sheet, keys, motion, extend, view_height);
            }
        }
    }

    fn travel(&mut self, sheet: &Sheet, keys: Keys, motion: Motion, extend: bool, height: f32) {
        if sheet.is_empty() {
            return;
        }
        let vertical = matches!(
            motion,
            Motion::Up | Motion::Down | Motion::PageUp | Motion::PageDown
        );
        // Without Shift, left and right first close the selection at that side.
        let (start, end) = self.ordered();
        let next = match motion {
            Motion::Left if !extend && !self.is_collapsed() => start,
            Motion::Right if !extend && !self.is_collapsed() => end,
            Motion::Left => left(sheet, self.focus),
            Motion::Right => right(sheet, self.focus),
            Motion::WordLeft => word_left(sheet, self.focus),
            Motion::WordRight => word_right(sheet, self.focus, keys),
            Motion::LineStart => {
                let laid = sheet.laid(self.focus.block);
                Point::new(self.focus.block, laid.line_ends(self.focus.offset).start)
            }
            Motion::LineEnd => {
                let laid = sheet.laid(self.focus.block);
                Point::new(self.focus.block, laid.line_ends(self.focus.offset).end)
            }
            Motion::PageStart => first_text(sheet).map_or(self.focus, |b| Point::new(b, 0)),
            Motion::PageEnd => {
                last_text(sheet).map_or(self.focus, |b| Point::new(b, sheet.block(b).text.len()))
            }
            Motion::Up | Motion::Down | Motion::PageUp | Motion::PageDown => {
                let goal = self.goal.unwrap_or_else(|| caret_x(sheet, self.focus));
                self.goal = Some(goal);
                match motion {
                    Motion::Up => line(sheet, self.focus, -1, goal),
                    Motion::Down => line(sheet, self.focus, 1, goal),
                    Motion::PageUp => page(sheet, self.focus, -height, goal),
                    _ => page(sheet, self.focus, height, goal),
                }
            }
        };
        if !vertical {
            self.goal = None;
        }
        self.focus = next;
        if !extend {
            self.anchor = next;
        }
    }

    /// A press of the pointer at a page point; with Shift it extends the selection.
    pub fn press(&mut self, sheet: &Sheet, x: f32, y: f32, extend: bool) {
        let Some(point) = point_at(sheet, x, y) else {
            return;
        };
        self.focus = point;
        if !extend {
            self.anchor = point;
        }
        self.goal = None;
    }

    /// The pointer moved with the button held: the selection follows it.
    pub fn drag(&mut self, sheet: &Sheet, x: f32, y: f32) {
        self.press(sheet, x, y, true);
    }

    /// A double click selects the word under it.
    pub fn word(&mut self, sheet: &Sheet, x: f32, y: f32) {
        let Some(point) = point_at(sheet, x, y) else {
            return;
        };
        let range = sheet.laid(point.block).word(x, y - sheet.top(point.block));
        *self = Self::new(
            Point::new(point.block, range.start),
            Point::new(point.block, range.end),
        );
    }
}

fn clamp(sheet: &Sheet, point: Point) -> Point {
    if sheet.is_empty() {
        return Point::default();
    }
    let block = point.block.min(sheet.len() - 1);
    let text = &sheet.block(block).text;
    Point::new(
        block,
        text.floor_char_boundary(point.offset.min(text.len())),
    )
}

fn first_text(sheet: &Sheet) -> Option<usize> {
    (0..sheet.len()).find(|index| sheet.block(*index).is_text())
}

fn last_text(sheet: &Sheet) -> Option<usize> {
    (0..sheet.len())
        .rev()
        .find(|index| sheet.block(*index).is_text())
}

fn previous_text(sheet: &Sheet, block: usize) -> Option<usize> {
    (0..block).rev().find(|index| sheet.block(*index).is_text())
}

fn next_text(sheet: &Sheet, block: usize) -> Option<usize> {
    (block + 1..sheet.len()).find(|index| sheet.block(*index).is_text())
}

fn end_of(sheet: &Sheet, block: usize) -> Point {
    Point::new(block, sheet.block(block).text.len())
}

/// One character back; at a block's start, the end of the text block before.
fn left(sheet: &Sheet, point: Point) -> Point {
    let text = &sheet.block(point.block).text;
    match text[..point.offset].grapheme_indices(true).next_back() {
        Some((index, _)) => Point::new(point.block, index),
        None => previous_text(sheet, point.block).map_or(point, |b| end_of(sheet, b)),
    }
}

fn right(sheet: &Sheet, point: Point) -> Point {
    let text = &sheet.block(point.block).text;
    match text[point.offset..].graphemes(true).next() {
        Some(grapheme) => Point::new(point.block, point.offset + grapheme.len()),
        None => next_text(sheet, point.block).map_or(point, |b| Point::new(b, 0)),
    }
}

fn is_word(segment: &str) -> bool {
    segment.chars().any(char::is_alphanumeric)
}

/// To the start of the word before, over spaces and punctuation.
fn word_left(sheet: &Sheet, point: Point) -> Point {
    let text = &sheet.block(point.block).text;
    if point.offset == 0 {
        return left(sheet, point);
    }
    let mut segments = text[..point.offset].split_word_bound_indices().rev();
    let mut at = 0;
    for (index, segment) in segments.by_ref() {
        at = index;
        if is_word(segment) {
            break;
        }
    }
    Point::new(point.block, at)
}

/// On Apple systems to the end of the word, elsewhere to the start of the next one.
fn word_right(sheet: &Sheet, point: Point, keys: Keys) -> Point {
    let text = &sheet.block(point.block).text;
    if point.offset >= text.len() {
        return right(sheet, point);
    }
    let rest = &text[point.offset..];
    let mut at = rest.len();
    match keys {
        Keys::Apple => {
            for (index, segment) in rest.split_word_bound_indices() {
                if is_word(segment) {
                    at = index + segment.len();
                    break;
                }
            }
        }
        Keys::Other => {
            let mut left_word = false;
            for (index, segment) in rest.split_word_bound_indices() {
                let space = segment.chars().all(char::is_whitespace);
                if index > 0 && !space && (left_word || !is_word(segment)) {
                    at = index;
                    break;
                }
                left_word = true;
            }
        }
    }
    Point::new(point.block, point.offset + at)
}

/// The caret's left edge, from the page's left.
fn caret_x(sheet: &Sheet, point: Point) -> f32 {
    sheet.laid(point.block).caret(point.offset).x
}

/// One line up or down at column `x`; past the block's first or last line, into the text block
/// above or below, and past the page's ends, to its start or end.
fn line(sheet: &Sheet, point: Point, delta: isize, x: f32) -> Point {
    let laid = sheet.laid(point.block);
    if let Some(offset) = laid.line_away(point.offset, delta, x) {
        return Point::new(point.block, offset);
    }
    let up = delta < 0;
    match above_below(sheet, point.block, up, x) {
        Some(block) => Point::new(block, sheet.laid(block).edge_line(up, x)),
        None if up => Point::new(point.block, 0),
        None => end_of(sheet, point.block),
    }
}

/// The text block right above or below `block` at column `x`: in its own cell first, then in
/// the bands above or below, where a table row gives the cell at `x`.
fn above_below(sheet: &Sheet, block: usize, up: bool, x: f32) -> Option<usize> {
    let cell = sheet.cell_blocks(block);
    let within = if up {
        (cell.start..block)
            .rev()
            .find(|index| sheet.block(*index).is_text())
    } else {
        (block + 1..cell.end).find(|index| sheet.block(*index).is_text())
    };
    if within.is_some() {
        return within;
    }
    let mut band = sheet.band_of(block);
    loop {
        band = if up {
            band.checked_sub(1)?
        } else {
            Some(band + 1).filter(|band| *band < sheet.bands().len())?
        };
        let cell = sheet.cell_at(band, x);
        let found = if up {
            cell.rev().find(|index| sheet.block(*index).is_text())
        } else {
            cell.into_iter().find(|index| sheet.block(*index).is_text())
        };
        if found.is_some() {
            return found;
        }
    }
}

/// A view's height up or down at column `x`.
fn page(sheet: &Sheet, point: Point, height: f32, x: f32) -> Point {
    let caret = sheet.laid(point.block).caret(point.offset);
    let y = sheet.top(point.block) + caret.y + caret.height / 2.0 + height;
    if y < 0.0 {
        return first_text(sheet).map_or(point, |b| Point::new(b, 0));
    }
    if y > sheet.height() {
        return last_text(sheet).map_or(point, |b| end_of(sheet, b));
    }
    point_at(sheet, x, y).unwrap_or(point)
}

/// The place nearest to a page point, in the nearest text block.
#[must_use]
pub fn point_at(sheet: &Sheet, x: f32, y: f32) -> Option<Point> {
    if sheet.is_empty() {
        return None;
    }
    let near = sheet.block_at(x, y);
    let block = if sheet.block(near).is_text() {
        near
    } else {
        next_text(sheet, near).or_else(|| previous_text(sheet, near))?
    };
    let top = sheet.top(block);
    let laid = sheet.laid(block);
    if y < top && block > near {
        return Some(Point::new(block, 0));
    }
    let y = (y - top).clamp(0.0, (laid.height - 0.5).max(0.0));
    Some(Point::new(block, laid.hit(x, y)))
}

#[cfg(test)]
mod tests;
