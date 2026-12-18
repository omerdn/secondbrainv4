//! Rich text editor on a `yrs` document (ADR-0034, E8.6): document, commands, layout and input.

pub mod blocks;
pub mod caret;
pub mod collab;
pub mod commands;
pub mod document;
pub mod editor;
pub mod keymap;
pub mod layout;
pub mod live;
pub mod rules;
pub mod sheet;
mod sync;
pub mod table;
pub mod tree;
pub mod view;

#[cfg(test)]
mod fixtures;
