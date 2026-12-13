//! Keeps the session between runs (T8.2.6): the token is stored when somebody signs in and removed
//! when the session is over, for whatever reason.

use std::time::Duration;

use client_core::session::{Session, Token};

use crate::secure_store::{SecureStore, StoreError};

const SERVICE: &str = "dev.routune.session";
/// Where the Tauri desktop app keeps its token (`apps/desktop`).
const OLD_SERVICE: &str = "app.secondbrain.desktop";
const ACCOUNT: &str = "session-token";

/// The waits before a change that could not be stored is tried again: a token that stays behind after
/// signing out would bring the session back at the next start (T8.2.16).
const RETRIES: [Duration; 5] = [
    Duration::from_millis(100),
    Duration::from_millis(500),
    Duration::from_secs(2),
    Duration::from_secs(10),
    Duration::from_secs(60),
];

/// What [`keep`] needs from a storage; the tests have one that fails.
trait Storage: Clone + Send + Sync + 'static {
    fn load(&self) -> Result<Option<Token>, StoreError>;
    fn save(&self, token: &Token) -> Result<(), StoreError>;
    fn clear(&self) -> Result<(), StoreError>;
}

impl Storage for TokenStore {
    fn load(&self) -> Result<Option<Token>, StoreError> {
        Self::load(self)
    }

    fn save(&self, token: &Token) -> Result<(), StoreError> {
        Self::save(self, token)
    }

    fn clear(&self) -> Result<(), StoreError> {
        Self::clear(self)
    }
}

/// Where the token is kept.
#[derive(Debug, Clone)]
pub struct TokenStore {
    current: SecureStore,
    old: Option<SecureStore>,
}

impl Default for TokenStore {
    fn default() -> Self {
        Self::new(SERVICE, OLD_SERVICE)
    }
}

impl TokenStore {
    /// `old_service` is the old app's entry. Only Windows lets another program read it: macOS ties
    /// it to the old app's signature, and the old mobile apps cannot be read by a different app.
    pub fn new(service: &str, old_service: &str) -> Self {
        Self {
            current: SecureStore::new(service, ACCOUNT),
            old: cfg!(target_os = "windows").then(|| SecureStore::new(old_service, ACCOUNT)),
        }
    }

    /// The token of the last session; otherwise the old app's, so that its user stays signed in.
    pub fn load(&self) -> Result<Option<Token>, StoreError> {
        let mut secret = self.current.load()?;
        if let (None, Some(old)) = (&secret, &self.old) {
            secret = old.load()?;
            if let Some(secret) = &secret {
                tracing::info!("continuing the session of the old app");
                self.current.save(secret)?;
            }
        }
        Ok(secret.map(Token::new))
    }

    /// Replaces the stored token.
    pub fn save(&self, token: &Token) -> Result<(), StoreError> {
        self.current.save(token.expose())
    }

    /// Forgets the token, the old app's too: otherwise the next start would bring it back.
    pub fn clear(&self) -> Result<(), StoreError> {
        let current = self.current.clear();
        if let Some(old) = &self.old {
            old.clear()?;
        }
        current
    }
}

/// Continues the last session, if there is one, and from then on stores every change. Returns once
/// the session is known, so the shell can choose its first screen.
///
/// A change that cannot be stored is tried a few more times. Where the secure storage does not work
/// at all, the session lasts until the app is closed; the token is not written anywhere else. Needs
/// a tokio runtime with its timer enabled.
pub async fn keep(session: Session, store: TokenStore) {
    keep_in(session, store).await;
}

async fn keep_in(session: Session, store: impl Storage) {
    let mut changes = session.subscribe();
    changes.mark_unchanged();
    match blocking(&store, Storage::load).await {
        // Somebody may have signed in meanwhile; that is stored below.
        Ok(Some(token)) if session.token().is_none() => {
            session.sign_in(token);
            changes.mark_unchanged();
        }
        Ok(_) => {}
        Err(error) => tracing::warn!(%error, "the last session could not be read"),
    }
    tokio::spawn(async move {
        while changes.changed().await.is_ok() {
            let mut waits = RETRIES.iter();
            while let Err(error) = store_newest(&session, &store).await {
                let Some(wait) = waits.next() else {
                    tracing::error!(%error, "the session could not be stored");
                    break;
                };
                tracing::warn!(%error, "the session could not be stored yet");
                tokio::select! {
                    () = tokio::time::sleep(*wait) => {}
                    // A newer change is stored at once, with tries of its own.
                    _ = changes.changed() => waits = RETRIES.iter(),
                }
            }
        }
    });
}

/// Stores the state of this moment, so a late try never undoes a newer change.
async fn store_newest(session: &Session, store: &impl Storage) -> Result<(), StoreError> {
    match session.token() {
        Some(token) => blocking(store, move |store| store.save(&token)).await,
        None => blocking(store, Storage::clear).await,
    }
}

async fn blocking<S: Storage, T: Send + 'static>(
    store: &S,
    work: impl FnOnce(&S) -> Result<T, StoreError> + Send + 'static,
) -> Result<T, StoreError> {
    let store = store.clone();
    tokio::task::spawn_blocking(move || work(&store))
        .await
        .unwrap_or_else(|_| Err(StoreError::interrupted()))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;

    /// Refuses the next `failures` changes, then works.
    #[derive(Clone, Default)]
    struct Flaky(Arc<Mutex<State>>);

    #[derive(Default)]
    struct State {
        token: Option<Token>,
        failures: usize,
        tries: usize,
    }

    impl Flaky {
        fn with(token: &str, failures: usize) -> Self {
            Self(Arc::new(Mutex::new(State {
                token: Some(Token::new(token)),
                failures,
                tries: 0,
            })))
        }

        fn change(&self, token: Option<Token>) -> Result<(), StoreError> {
            let mut state = self.0.lock().unwrap();
            state.tries += 1;
            if state.failures > 0 {
                state.failures -= 1;
                return Err(StoreError::interrupted());
            }
            state.token = token;
            Ok(())
        }

        fn token(&self) -> Option<Token> {
            self.0.lock().unwrap().token.clone()
        }

        fn tries(&self) -> usize {
            self.0.lock().unwrap().tries
        }
    }

    impl Storage for Flaky {
        fn load(&self) -> Result<Option<Token>, StoreError> {
            Ok(self.token())
        }

        fn save(&self, token: &Token) -> Result<(), StoreError> {
            self.change(Some(token.clone()))
        }

        fn clear(&self) -> Result<(), StoreError> {
            self.change(None)
        }
    }

    /// The clock is the test's: waiting takes no time.
    async fn after(wait: Duration) {
        tokio::time::sleep(wait).await;
    }

    #[tokio::test(start_paused = true)]
    async fn a_refused_removal_is_tried_again() {
        let store = Flaky::with("tok", 3);
        let session = Session::new();
        keep_in(session.clone(), store.clone()).await;
        session.sign_out();
        after(Duration::from_secs(5)).await;
        assert_eq!(store.token(), None);
        assert_eq!(store.tries(), 4);
    }

    #[tokio::test(start_paused = true)]
    async fn a_broken_storage_is_left_alone_until_the_next_change() {
        let store = Flaky::with("tok", usize::MAX);
        let session = Session::new();
        keep_in(session.clone(), store.clone()).await;
        session.sign_out();
        after(Duration::from_secs(3600)).await;
        assert_eq!(store.tries(), 1 + RETRIES.len());

        store.0.lock().unwrap().failures = 0;
        session.sign_in(Token::new("new"));
        after(Duration::from_secs(1)).await;
        assert_eq!(store.token(), Some(Token::new("new")));
    }

    #[tokio::test(start_paused = true)]
    async fn a_late_try_does_not_undo_a_newer_session() {
        let store = Flaky::with("old", 4);
        let session = Session::new();
        keep_in(session.clone(), store.clone()).await;
        session.sign_out();
        // The fourth try failed; the next one is ten seconds away.
        after(Duration::from_secs(3)).await;
        assert_eq!(store.tries(), 4);
        session.sign_in(Token::new("new"));
        after(Duration::from_millis(1)).await;
        assert_eq!(store.token(), Some(Token::new("new")));
        after(Duration::from_secs(3600)).await;
        assert_eq!(store.token(), Some(Token::new("new")));
        assert_eq!(store.tries(), 5);
    }
}
