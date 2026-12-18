//! The "/" block menu (`Y4`, design: Defter): typing "/" at a line's start or after a space lists
//! the blocks the toolbar makes; what is typed after it narrows the list. It opens only on this
//! person's own typing, never in a code block, and in a table it leaves out the table (`Y4`).

use client_core::i18n::Language;
use client_core::key;

use crate::blocks::{Block, Shape};
use crate::commands::Command;
use crate::document::Kind;

/// A block the menu offers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Entry {
    Heading1,
    Heading2,
    Tasks,
    Bullets,
    Numbers,
    Quote,
    Code,
    Table,
}

impl Entry {
    pub const ALL: [Self; 8] = [
        Self::Heading1,
        Self::Heading2,
        Self::Tasks,
        Self::Bullets,
        Self::Numbers,
        Self::Quote,
        Self::Code,
        Self::Table,
    ];

    /// Its name in the texts (`editor.slash.items.<name>`) and the toolbar.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Heading1 => "h1",
            Self::Heading2 => "h2",
            Self::Tasks => "taskList",
            Self::Bullets => "bulletList",
            Self::Numbers => "orderedList",
            Self::Quote => "blockquote",
            Self::Code => "codeBlock",
            Self::Table => "table",
        }
    }

    /// The Markdown shortcut that does the same, shown beside it.
    #[must_use]
    pub fn shortcut(self) -> &'static str {
        match self {
            Self::Heading1 => "#",
            Self::Heading2 => "##",
            Self::Tasks => "[]",
            Self::Bullets => "-",
            Self::Numbers => "1.",
            Self::Quote => ">",
            Self::Code => "```",
            Self::Table => "",
        }
    }

    fn title(self, language: Language) -> &'static str {
        let key = match self {
            Self::Heading1 => key!("editor.slash.items.h1.title"),
            Self::Heading2 => key!("editor.slash.items.h2.title"),
            Self::Tasks => key!("editor.slash.items.taskList.title"),
            Self::Bullets => key!("editor.slash.items.bulletList.title"),
            Self::Numbers => key!("editor.slash.items.orderedList.title"),
            Self::Quote => key!("editor.slash.items.blockquote.title"),
            Self::Code => key!("editor.slash.items.codeBlock.title"),
            Self::Table => key!("editor.slash.items.table.title"),
        };
        language.text(key)
    }

    /// What choosing it does once the "/" and what follows it are gone.
    #[must_use]
    pub fn command(self) -> Command {
        match self {
            Self::Heading1 => Command::Heading(1),
            Self::Heading2 => Command::Heading(2),
            Self::Tasks => Command::List(Kind::TaskList),
            Self::Bullets => Command::List(Kind::BulletList),
            Self::Numbers => Command::List(Kind::OrderedList),
            Self::Quote => Command::Quote,
            Self::Code => Command::Code,
            Self::Table => Command::Table,
        }
    }
}

/// The "/word" that ends at the caret: where its "/" is, and the word.
#[must_use]
pub fn typed(block: &Block, offset: usize) -> Option<(usize, String)> {
    if !block.is_text() || block.shape == Shape::Code {
        return None;
    }
    let before = block.text.get(..offset)?;
    let slash = before.rfind('/')?;
    let word = &before[slash + 1..];
    if !word.chars().all(char::is_alphanumeric) {
        return None;
    }
    let opens = before[..slash]
        .chars()
        .next_back()
        .is_none_or(char::is_whitespace);
    opens.then(|| (slash, word.to_owned()))
}

/// Lower case without accents, so "basl" finds "Başlık" and "alinti" finds "Alıntı".
fn fold(text: &str) -> String {
    Language::Turkish
        .lowercase(text)
        .chars()
        .map(|c| match c {
            'ı' => 'i',
            'ç' => 'c',
            'ğ' => 'g',
            'ö' => 'o',
            'ş' => 's',
            'ü' => 'u',
            'â' => 'a',
            'î' => 'i',
            'û' => 'u',
            other => other,
        })
        .collect()
}

/// The entries whose name, or a word of their title in any language, starts with `word`.
#[must_use]
pub fn entries(word: &str, in_table: bool) -> Vec<Entry> {
    let needle = fold(word);
    Entry::ALL
        .into_iter()
        .filter(|entry| !(in_table && *entry == Entry::Table))
        .filter(|entry| {
            needle.is_empty()
                || entry.name().to_lowercase().starts_with(&needle)
                || Language::ALL.iter().any(|language| {
                    fold(entry.title(*language))
                        .split_whitespace()
                        .any(|part| part.starts_with(&needle))
                })
        })
        .collect()
}

#[cfg(test)]
mod tests;
