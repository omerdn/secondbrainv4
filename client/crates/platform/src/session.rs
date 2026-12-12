//! Keeps the session between runs (T8.2.6): the token is stored when somebody signs in and removed
//! when the session is over, for whatever reason.

use client_core::session::{Session, Token};

use crate::secure_store::{SecureStore, StoreError};

const SERVICE: &str = "dev.routune.session";
/// Where the Tauri desktop app keeps its token (`apps/desktop`).
const OLD_SERVICE: &str = "app.secondbrain.desktop";
const ACCOUNT: &str = "session-token";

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
/// Where the secure storage does not work, the session lasts until the app is closed; the token is
/// not written anywhere else. Needs a tokio runtime.
pub async fn keep(session: Session, store: TokenStore) {
    let mut changes = session.subscribe();
    changes.mark_unchanged();
    match blocking(&store, TokenStore::load).await {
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
            // The newest state; changes in between do not matter.
            let result = match session.token() {
                Some(token) => blocking(&store, move |store| store.save(&token)).await,
                None => blocking(&store, TokenStore::clear).await,
            };
            if let Err(error) = result {
                tracing::warn!(%error, "the session could not be stored");
            }
        }
    });
}

async fn blocking<T: Send + 'static>(
    store: &TokenStore,
    work: impl FnOnce(&TokenStore) -> Result<T, StoreError> + Send + 'static,
) -> Result<T, StoreError> {
    let store = store.clone();
    tokio::task::spawn_blocking(move || work(&store))
        .await
        .unwrap_or_else(|_| Err(StoreError::interrupted()))
}
