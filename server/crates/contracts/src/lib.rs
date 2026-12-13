//! Wire format shared by the server and the client (T8.2.2, ARCHITECTURE §3.3): requests,
//! responses, error codes and `/ws` messages.
//!
//! - Types only: no business rule, query, permission check or HTTP framework. The server keeps
//!   its validation in the module that owns the endpoint.
//! - Every type can be written and read, because one side sends what the other receives.
//! - Installed clients may be older than the server. They ignore unknown fields, and enums whose
//!   new values they must survive have an `Unknown` variant that only a reader ever produces.
//!   Fields change in the order expand, migrate, contract.
//! - Doc comments are copied into `packages/api-types`; keep them when moving a type.

// Moved docs name server items (`AppError::code`), and the generated TypeScript repeats them.
#![allow(rustdoc::broken_intra_doc_links)]

pub mod access;
pub mod client;
pub mod error;
pub mod exports;
pub mod finance;
pub mod goals;
pub mod id;
pub mod identity;
pub mod items;
pub mod lifestyle;
pub mod notebooks;
pub mod notifications;
pub mod page;
pub mod routines;
pub mod search;
pub mod sessions;
pub mod social;
pub mod tasks;
pub mod teams;
pub mod templates;
pub mod today;
pub mod tracking;
pub mod wrapped;
pub mod ws;

pub use id::Id;

use serde::{Deserialize, Deserializer};

/// For `Option<Option<T>>` in a PATCH body: tells an explicit `null` (`Some(None)`, clear the
/// field) from an absent one (`None`, leave it). Use with `#[serde(default)]`.
pub(crate) fn present<'de, D, T>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(deserializer).map(Some)
}
