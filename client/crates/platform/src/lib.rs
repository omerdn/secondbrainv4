//! Operating system services behind plain Rust interfaces: secure storage, notifications, tray, deep
//! links, sharing and updates (E8.2, E8.8).
//!
//! The only library crate where `unsafe` and `cfg(target_os)` are allowed; features never see either.
