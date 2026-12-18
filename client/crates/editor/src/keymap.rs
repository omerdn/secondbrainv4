//! Which editing command a key press is, under the platform's conventions; "Mod" is ⌘ on Apple
//! systems and Ctrl elsewhere. The keys are the web editor's (TipTap's):
//!
//! - Backspace and Delete; with ⌥ (Ctrl elsewhere) a word, with ⌘ to the line's start or end;
//!   Ctrl+H and Ctrl+D on Apple systems, as in their text fields.
//! - Return; Shift+Return or Mod+Return a line break. Tab and Shift+Tab in lists.
//! - Mod+B bold, Mod+I italic, Mod+U underline, Mod+Shift+S strike, Mod+E code.
//! - Mod+Alt+0 paragraph, Mod+Alt+1…6 headings, Mod+Alt+C code block, Mod+Shift+7 numbered,
//!   Mod+Shift+8 bullet and Mod+Shift+9 to-do list, Mod+Shift+B quote.
//! - Mod+Z undo, Mod+Shift+Z and Mod+Y redo.
//!
//! The window reports a key with the character it makes, so with Shift or ⌥ a digit can arrive
//! as a symbol: Mod+Shift+7 is `&` on a US keyboard and `/` on a Turkish one. Both are taken;
//! where the two layouts disagree (`(` is Shift+9 in the US and Shift+8 in Turkey) the Turkish
//! one wins.

use crate::caret::{Key, Keys, Motion, Press, command};
use crate::commands::Command;
use crate::document::{Kind, MarkKind};

/// An editing key.
#[derive(Clone, Debug, PartialEq)]
pub enum Edit {
    Run(Command),
    /// Backspace or Delete over what the caret's `motion` crosses.
    Delete {
        forward: bool,
        motion: Motion,
    },
}

/// The digit a key with ⌥ or Shift stands for.
fn digit(character: char) -> Option<u8> {
    match character {
        '0'..='9' => Some(character as u8 - b'0'),
        // ⌥ and a digit on a Mac.
        'º' => Some(0),
        '¡' => Some(1),
        '™' => Some(2),
        '£' => Some(3),
        '¢' => Some(4),
        '∞' => Some(5),
        '§' => Some(6),
        '¶' => Some(7),
        '•' => Some(8),
        'ª' => Some(9),
        // Shift and a digit: US and Turkish keyboards.
        '&' | '/' => Some(7),
        '*' | '(' => Some(8),
        ')' => Some(9),
        _ => None,
    }
}

/// What a key press does in the page, if it is an editing key.
#[must_use]
pub fn edit(keys: Keys, press: Press) -> Option<Edit> {
    let modifier = command(keys, press);
    let run = |command| Some(Edit::Run(command));
    match press.key {
        Key::Backspace | Key::Delete => {
            let forward = press.key == Key::Delete;
            let motion = match (keys, forward) {
                (Keys::Apple, false) if press.meta => Motion::LineStart,
                (Keys::Apple, true) if press.meta => Motion::LineEnd,
                (Keys::Apple, false) if press.alt => Motion::WordLeft,
                (Keys::Apple, true) if press.alt => Motion::WordRight,
                (Keys::Other, false) if press.control => Motion::WordLeft,
                (Keys::Other, true) if press.control => Motion::WordRight,
                (_, false) => Motion::Left,
                (_, true) => Motion::Right,
            };
            Some(Edit::Delete { forward, motion })
        }
        Key::Enter if press.shift || modifier => run(Command::HardBreak),
        Key::Enter => run(Command::Enter),
        Key::Tab if press.shift => run(Command::Outdent),
        Key::Tab if !modifier && !press.alt => run(Command::Indent),
        Key::Char(character) if keys == Keys::Apple && press.control && !press.meta => {
            match character {
                'h' | 'H' => Some(Edit::Delete {
                    forward: false,
                    motion: Motion::Left,
                }),
                'd' | 'D' => Some(Edit::Delete {
                    forward: true,
                    motion: Motion::Right,
                }),
                _ => None,
            }
        }
        Key::Char(character) if modifier && press.alt => match character {
            'c' | 'C' | 'ç' | 'Ç' => run(Command::Code),
            _ => match digit(character)? {
                0 => run(Command::Paragraph),
                level @ 1..=6 => run(Command::Heading(level)),
                _ => None,
            },
        },
        Key::Char(character) if modifier && press.shift => match character {
            'z' | 'Z' => run(Command::Redo),
            's' | 'S' => run(Command::Mark(MarkKind::Strike)),
            'b' | 'B' => run(Command::Quote),
            _ => match digit(character)? {
                7 => run(Command::List(Kind::OrderedList)),
                8 => run(Command::List(Kind::BulletList)),
                9 => run(Command::List(Kind::TaskList)),
                _ => None,
            },
        },
        Key::Char(character) if modifier => match character {
            'z' | 'Z' => run(Command::Undo),
            'y' | 'Y' => run(Command::Redo),
            'b' | 'B' => run(Command::Mark(MarkKind::Bold)),
            'i' | 'I' => run(Command::Mark(MarkKind::Italic)),
            'u' | 'U' => run(Command::Mark(MarkKind::Underline)),
            'e' | 'E' => run(Command::Mark(MarkKind::Code)),
            _ => None,
        },
        _ => None,
    }
}

/// Whether a key press types `text` into the page: a character without Mod (on Windows, Ctrl
/// with Alt is AltGr, which types).
#[must_use]
pub fn types(keys: Keys, press: Press, text: &str) -> bool {
    let typing = match keys {
        Keys::Apple => !press.meta && !press.control,
        Keys::Other => !press.control || press.alt,
    };
    typing
        && !text.is_empty()
        && text
            .chars()
            .all(|c| !c.is_control() && !('\u{f700}'..='\u{f8ff}').contains(&c))
}

#[cfg(test)]
mod tests;
