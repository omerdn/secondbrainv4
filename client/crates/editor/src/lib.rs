//! Rich text editor on a `yrs` document (ADR-0034, E8.6): document, commands, layout and input.

pub mod blocks;
pub mod cards;
pub mod caret;
pub mod clip;
pub mod collab;
pub mod commands;
pub mod document;
pub mod editor;
pub mod field;
pub mod format;
pub mod keymap;
pub mod layout;
pub mod live;
pub mod paste;
pub mod rules;
pub mod sheet;
pub mod slash;
mod sync;
pub mod table;
pub mod tree;
pub mod view;

#[cfg(test)]
mod fixtures;
