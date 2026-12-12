//! `identity`: Users, authentication, sessions, friendships and blocking.
//!
//! Owns the `users`, `auth_identities` and `sessions` tables (ADR-0007). Other modules use
//! [`IdentityService`] and the [`http::Authenticated`] extractor, never these tables.
//!
//! - [`password`]: argon2id hashing (ADR-0016)
//! - [`token`]: opaque 256-bit session tokens, stored as SHA-256 digests
//! - [`service`]: register, login, authenticate, session list and revocation
//! - [`email_flow`]: e-mail verification and password reset
//! - [`oauth`]: Google / Apple sign-in and account linking
//! - [`profile`]: the user's own profile (display name, avatar URL, time zone, language)
//! - [`events`]: domain events (`SessionsEnded`)
//! - [`cleanup`]: daily deletion of expired sessions, e-mail tokens and OAuth states
//! - [`http`]: `/auth/*` and `/me` endpoints

pub mod cleanup;
pub mod deletion;
pub mod email_flow;
pub mod events;
pub mod http;
pub mod legal;
pub mod model;
pub mod oauth;
pub mod password;
pub mod password_change;
pub mod profile;
pub mod rate_limit;
pub mod service;
pub mod token;
pub mod username;

pub use events::SessionsEnded;
pub use model::{SessionId, UserId, Validate};
pub use service::{AuthContext, EmailSettings, IdentityService};
