//! The application's tests: one program, so Slint and the app are linked once rather than once
//! per file (T8.2.17). Every module was a test program of its own; each test still prepares its own
//! thread (`client_testing::ui::start`).

// Test-only code: panicking on unexpected failure is the desired behaviour.
#![allow(clippy::expect_used, clippy::unwrap_used)]

mod support;

mod account;
mod board;
mod budget;
mod calendar;
mod collab;
mod collections;
mod detail;
mod editor;
mod friends;
mod gallery;
mod goal;
mod lifestyle;
mod log_lines;
mod navigation;
mod notes;
mod notifications;
mod process;
mod routine;
mod screens;
mod search;
mod session;
mod settings;
mod sharing;
mod state;
mod status;
mod system_bars;
mod tags;
mod task;
mod teams;
mod templates;
mod text_size;
mod texts;
mod theme;
mod theme_choice;
mod toasts;
mod today;
mod tracker;
mod unread;
mod values;
mod workspace_layout;
mod wrapped;
