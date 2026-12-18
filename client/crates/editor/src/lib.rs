//! Rich text editor on a `yrs` document (ADR-0034, E8.6): document, commands, layout and input.

pub mod blocks;
pub mod caret;
pub mod document;
pub mod layout;
pub mod sheet;
pub mod view;

#[cfg(test)]
mod fixtures;
