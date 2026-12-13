//! Tools for the client's tests (T8.2.8). Only ever a dev-dependency.
//!
//! Examples: `client/README.md`, "Testler".

// Everything here runs inside tests, where a panic is the report.
#![allow(clippy::expect_used, clippy::print_stderr, clippy::unwrap_used)]

pub mod backend;
mod clock;
pub mod server;
#[cfg(feature = "ui")]
pub mod ui;

pub use clock::TestClock;
