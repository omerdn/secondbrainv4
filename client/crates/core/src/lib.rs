//! Client core: session, HTTP, `/ws`, connection state, queries, language and preferences (E8.2).
//!
//! Never depends on Slint, so everything here is tested without opening a window.

pub mod account;
pub mod api;
pub mod board;
pub mod budget;
pub mod calendar;
pub mod charts;
pub mod clock;
pub mod collab;
pub mod collections;
pub mod colors;
pub mod connection;
pub mod creation;
pub mod goal;
pub mod i18n;
pub mod lifestyle;
pub mod modules;
pub mod notes;
pub mod notifications;
pub mod pictures;
pub mod preferences;
pub mod process;
pub mod route;
pub mod routine;
pub mod search;
pub mod session;
pub mod shortcuts;
pub mod social;
pub mod state;
pub mod tags;
pub mod task;
pub mod teams;
pub mod templates;
pub mod theme;
pub mod today;
pub mod tracker;
pub mod version;
pub mod work;
pub mod wrapped;

/// Requests, responses and `/ws` messages, shared with the server. Other crates reach them here.
pub use contracts;

/// Version of the installed client, reported to the server and shown to the user.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
