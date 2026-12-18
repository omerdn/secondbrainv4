//! Requests to the server (T8.2.3).
//!
//! - Reading is [`Api::get`]. Changing something is [`Api::submit`], which cannot be called without
//!   a [`Submission`] and therefore always sends an idempotency key (ADR-0003).
//! - Every failure is an [`ApiError`]; a request never hangs longer than [`TIMEOUT`], so a change in
//!   flight always ends as applied or as an error the user sees (`BP3`).
//! - When the server refuses the token, the shared [`Session`] ends. Callers do not handle that.
//! - Logs hold the method, the first part of the path, the status and the time. Paths, queries,
//!   bodies and headers can be personal and are never logged.
//!
//! Needs a tokio runtime with I/O and time; never call it from the interface thread.

mod change;
mod error;

use std::sync::Arc;
use std::time::{Duration, Instant};

use reqwest::header::{ACCEPT, AUTHORIZATION, CONTENT_TYPE, HeaderValue, RETRY_AFTER};
use reqwest::{Client, Method, Url, redirect};
use rustls_platform_verifier::BuilderVerifierExt;
use serde::de::{DeserializeOwned, IgnoredAny};

pub use change::{Change, Submission};
pub use error::{ApiError, Failure};

use tokio::sync::Notify;

use crate::session::Session;

/// Longest wait for a connection.
pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// Longest wait for a whole answer.
pub const TIMEOUT: Duration = Duration::from_secs(30);

const IDEMPOTENCY_KEY: &str = "idempotency-key";

/// For answers without content (204) or whose content does not matter.
pub type Nothing = IgnoredAny;

/// Where this client runs; `client-platform` knows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    MacOs,
    Windows,
    Android,
    Ios,
}

impl Platform {
    /// As sent to the server.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::MacOs => "macos",
            Self::Windows => "windows",
            Self::Android => "android",
            Self::Ios => "ios",
        }
    }
}

/// The API could not be set up; the app cannot run.
#[derive(Debug)]
pub struct SetupError(String);

impl std::fmt::Display for SetupError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "the API client could not be set up: {}", self.0)
    }
}

impl std::error::Error for SetupError {}

/// Client of the server's HTTP API. Clones share connections and the session.
#[derive(Clone)]
pub struct Api {
    client: Client,
    base: Url,
    session: Session,
    user_agent: Arc<str>,
    tls: Arc<rustls::ClientConfig>,
    unanswered: Arc<Notify>,
}

impl Api {
    /// `origin` is the API's address, e.g. `https://api.routune.dev`.
    pub fn new(origin: &str, platform: Platform, session: Session) -> Result<Self, SetupError> {
        let failed = |error: &dyn std::fmt::Display| SetupError(error.to_string());
        let base = Url::parse(origin).map_err(|error| failed(&error))?;
        let tls = tls(platform).map_err(|error| failed(&error))?;
        // "Routune/0.1.0 (macos)": the version and platform the server sees.
        let user_agent = format!("Routune/{} ({})", crate::VERSION, platform.as_str());
        let client = Client::builder()
            .user_agent(&user_agent)
            .tls_backend_preconfigured(tls.clone())
            .connect_timeout(CONNECT_TIMEOUT)
            .timeout(TIMEOUT)
            // The API does not redirect; following one could carry a request somewhere else.
            .redirect(redirect::Policy::none())
            .build()
            .map_err(|error| failed(&error))?;
        Ok(Self {
            client,
            base,
            session,
            user_agent: user_agent.into(),
            tls: Arc::new(tls),
            unanswered: Arc::default(),
        })
    }

    /// The session requests are sent with.
    pub fn session(&self) -> &Session {
        &self.session
    }

    /// Notified when a request got no answer, a sign that the connection may be gone (`BP5`).
    pub(crate) fn unanswered(&self) -> Arc<Notify> {
        Arc::clone(&self.unanswered)
    }

    /// Whether the server answers at all. Says nothing to [`unanswered`](Self::unanswered), whose
    /// listener is the one asking.
    pub(crate) async fn is_reachable(&self, within: Duration) -> bool {
        let request = self.client.get(self.url("/health", &[])).timeout(within);
        matches!(request.send().await, Ok(answer) if answer.status().is_success())
    }

    /// Address of the live channel.
    pub(crate) fn socket_url(&self) -> Url {
        let mut url = self.url("/ws", &[]);
        let scheme = if url.scheme() == "https" { "wss" } else { "ws" };
        // Both are "special" schemes, so this cannot be refused.
        let _ = url.set_scheme(scheme);
        url
    }

    /// Address of a page's live editing channel (`/collab/{page}`).
    pub(crate) fn collab_url(&self, page: uuid::Uuid) -> Url {
        let mut url = self.url(&format!("/collab/{page}"), &[]);
        let scheme = if url.scheme() == "https" { "wss" } else { "ws" };
        let _ = url.set_scheme(scheme);
        url
    }

    pub(crate) fn user_agent(&self) -> &str {
        &self.user_agent
    }

    pub(crate) fn tls(&self) -> &Arc<rustls::ClientConfig> {
        &self.tls
    }

    /// Reads `path`. Query values are encoded here.
    pub async fn get<T: DeserializeOwned>(
        &self,
        path: &str,
        query: &[(&str, &str)],
    ) -> Result<T, ApiError> {
        self.send(Method::GET, path, query, None, None).await
    }

    /// Sends a change. It is never repeated automatically: after a failure the user decides, and
    /// sending the same change through the same [`Submission`] cannot apply it twice.
    pub async fn submit<T: DeserializeOwned>(
        &self,
        submission: &mut Submission,
        change: Change,
    ) -> Result<T, ApiError> {
        let key = submission.key_for(&change);
        let result = self.send_change(change, &key).await;
        submission.answered(&result);
        result
    }

    /// One attempt to send a change; `key` comes from its [`Submission`].
    pub(crate) async fn send_change<T: DeserializeOwned>(
        &self,
        change: Change,
        key: &str,
    ) -> Result<T, ApiError> {
        let Change {
            method,
            path,
            query,
            body,
        } = change;
        let query: Vec<(&str, &str)> = query
            .iter()
            .map(|(name, value)| (*name, value.as_str()))
            .collect();
        self.send(method, &path, &query, body, Some(key)).await
    }

    async fn send<T: DeserializeOwned>(
        &self,
        method: Method,
        path: &str,
        query: &[(&str, &str)],
        body: Option<Vec<u8>>,
        key: Option<&str>,
    ) -> Result<T, ApiError> {
        let token = self.session.token();
        let mut request = self
            .client
            .request(method.clone(), self.url(path, query))
            .header(ACCEPT, "application/json");
        if let Some(token) = &token {
            let value = HeaderValue::try_from(format!("Bearer {}", token.expose()));
            if let Ok(mut value) = value {
                // Keeps it out of the HTTP library's own logs.
                value.set_sensitive(true);
                request = request.header(AUTHORIZATION, value);
            }
        }
        if let Some(key) = key {
            request = request.header(IDEMPOTENCY_KEY, key);
        }
        if let Some(body) = body {
            request = request.header(CONTENT_TYPE, "application/json").body(body);
        }

        let started = Instant::now();
        let result = receive(request).await;
        let took_ms = started.elapsed().as_millis();
        let area = area(path);
        match &result {
            Ok(_) => tracing::debug!(%method, area, took_ms, "request done"),
            Err(error) => tracing::warn!(%method, area, took_ms, %error, "request failed"),
        }
        if matches!(&result, Err(error) if error.failure == Failure::Network) {
            self.unanswered.notify_one();
        }
        if let (Err(error), Some(token)) = (&result, &token)
            && error.code() == Some(contracts::error::ErrorCode::Unauthenticated)
        {
            self.session.refused(token);
        }
        result
    }

    fn url(&self, path: &str, query: &[(&str, &str)]) -> Url {
        let mut url = self.base.clone();
        url.set_path(&format!(
            "{}/{}",
            self.base.path().trim_end_matches('/'),
            path.trim_start_matches('/')
        ));
        if !query.is_empty() {
            url.query_pairs_mut().extend_pairs(query);
        }
        url
    }
}

/// `/items/…/links` → `items`.
fn area(path: &str) -> &str {
    path.trim_start_matches('/')
        .split(['/', '?'])
        .next()
        .unwrap_or_default()
}

async fn receive<T: DeserializeOwned>(request: reqwest::RequestBuilder) -> Result<T, ApiError> {
    // The library's errors name the URL; only the kind of failure is kept.
    let response = request.send().await.map_err(|_| ApiError::network())?;
    let status = response.status();
    let retry_after = response
        .headers()
        .get(RETRY_AFTER)
        .and_then(|value| value.to_str().ok()?.parse().ok())
        .map(Duration::from_secs);
    let body = response.bytes().await.map_err(|_| ApiError::network())?;
    if !status.is_success() {
        return Err(ApiError::from_answer(status, retry_after, &body));
    }
    let body: &[u8] = if body.is_empty() { b"null" } else { &body };
    serde_json::from_slice(body).map_err(|_| ApiError::unexpected(status))
}

/// Desktop and iOS trust what the operating system trusts, so antivirus and company proxies that
/// inspect traffic keep working. On Android that needs a Java class in the package, which the app
/// does not have; there the roots are built in.
fn tls(platform: Platform) -> Result<rustls::ClientConfig, rustls::Error> {
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let builder = rustls::ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()?;
    let builder = if platform == Platform::Android {
        builder.with_root_certificates(rustls::RootCertStore {
            roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
        })
    } else {
        builder.with_platform_verifier()?
    };
    Ok(builder.with_no_client_auth())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urls_keep_the_base_path_and_encode_the_query() {
        let url = |origin: &str, path: &str, query: &[(&str, &str)]| {
            Api::new(origin, Platform::MacOs, Session::new())
                .unwrap()
                .url(path, query)
                .to_string()
        };
        assert_eq!(url("http://api.test/", "/me", &[]), "http://api.test/me");
        assert_eq!(
            url("http://api.test/v1", "/me", &[]),
            "http://api.test/v1/me"
        );
        assert_eq!(
            url(
                "http://api.test",
                "/search",
                &[("q", "a&b ç"), ("limit", "5")]
            ),
            "http://api.test/search?q=a%26b+%C3%A7&limit=5"
        );
        // A name in a path cannot turn into a query.
        assert_eq!(
            url("http://api.test", "/x/a?b", &[]),
            "http://api.test/x/a%3Fb"
        );
    }

    #[test]
    fn every_platform_has_working_tls_settings() {
        for platform in [Platform::MacOs, Platform::Android] {
            assert!(Api::new("https://api.test", platform, Session::new()).is_ok());
        }
        assert!(Api::new("not an address", Platform::MacOs, Session::new()).is_err());
    }

    #[test]
    fn only_the_first_part_of_a_path_is_logged() {
        assert_eq!(area("/search?q=secret"), "search");
        assert_eq!(area("/items/01936d3c/links"), "items");
        assert_eq!(area("/"), "");
    }
}
