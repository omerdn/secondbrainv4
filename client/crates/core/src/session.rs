//! Who is signed in (ADR-0020, ARCHITECTURE §15).
//!
//! One [`Session`] is shared by everything that talks to the server. It is the only place that
//! knows the token and the only place that announces that a session is over, so the shell can show
//! the sign-in screen from a single listener. Keeping the token between runs is T8.2.6.

use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use tokio::sync::watch;

/// A session token. Its `Debug` output hides the value, so it cannot reach a log by accident.
#[derive(Clone, PartialEq, Eq)]
pub struct Token(String);

impl Token {
    /// Wraps the token of an `AuthResponse` or of the secure storage.
    pub fn new(token: impl Into<String>) -> Self {
        Self(token.into())
    }

    /// The secret itself: for the `Authorization` header and the secure storage only.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Token {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Token(…)")
    }
}

/// What the shell shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionState {
    /// Nobody is signed in.
    SignedOut,
    /// The server no longer accepts the session (expired, or ended on another device). The same
    /// screen as [`SignedOut`](Self::SignedOut), with a word about why.
    Ended,
    /// There is a token. The server has the last word on whether it is still valid.
    SignedIn,
}

/// Shared handle; clones refer to the same session.
#[derive(Clone)]
pub struct Session(Arc<Inner>);

struct Inner {
    token: Mutex<Option<Token>>,
    state: watch::Sender<SessionState>,
}

impl Default for Session {
    fn default() -> Self {
        Self::new()
    }
}

impl Session {
    /// A session with nobody signed in.
    pub fn new() -> Self {
        Self(Arc::new(Inner {
            token: Mutex::new(None),
            state: watch::Sender::new(SessionState::SignedOut),
        }))
    }

    /// Starts a session after signing in or with a stored token.
    pub fn sign_in(&self, token: Token) {
        let mut current = self.lock();
        *current = Some(token);
        self.0.state.send_replace(SessionState::SignedIn);
    }

    /// Forgets the session because the user asked to.
    pub fn sign_out(&self) {
        let mut current = self.lock();
        *current = None;
        self.0.state.send_replace(SessionState::SignedOut);
    }

    /// The server refused `token`. Ignored when another session has started since: a late answer
    /// to an old request must not sign the new user out.
    pub(crate) fn refused(&self, token: &Token) {
        let mut current = self.lock();
        if current.as_ref() == Some(token) {
            *current = None;
            self.0.state.send_replace(SessionState::Ended);
        }
    }

    /// The token to send, if somebody is signed in.
    pub fn token(&self) -> Option<Token> {
        self.lock().clone()
    }

    /// The state now.
    pub fn state(&self) -> SessionState {
        *self.0.state.borrow()
    }

    /// Follows the state. The shell is the one listener that switches to the sign-in screen.
    pub fn subscribe(&self) -> watch::Receiver<SessionState> {
        self.0.state.subscribe()
    }

    /// State changes are sent while the lock is held, so token and state always agree.
    fn lock(&self) -> MutexGuard<'_, Option<Token>> {
        self.0.token.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refused_token_ends_only_its_own_session() {
        let session = Session::new();
        let old = Token::new("old");
        session.sign_in(old.clone());
        session.sign_in(Token::new("new"));
        session.refused(&old);
        assert_eq!(session.state(), SessionState::SignedIn);

        session.refused(&Token::new("new"));
        assert_eq!(session.state(), SessionState::Ended);
        assert_eq!(session.token(), None);

        // Signing out is not undone by a late refusal.
        session.sign_in(old.clone());
        session.sign_out();
        session.refused(&old);
        assert_eq!(session.state(), SessionState::SignedOut);
    }

    #[test]
    fn the_token_is_not_printed() {
        assert!(!format!("{:?}", Token::new("secret")).contains("secret"));
    }
}
