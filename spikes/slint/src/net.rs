//! Minimal HTTP layer: everything runs on a background runtime, the UI thread never waits.
use serde::Deserialize;

pub type Failure = Box<dyn std::error::Error + Send + Sync>;

#[derive(Deserialize)]
struct Auth { token: Option<String>, user: User }
#[derive(Deserialize, Clone)]
#[allow(dead_code)]
pub struct User { pub id: String, pub username: Option<String> }
#[derive(Clone)]
#[allow(dead_code)]
pub struct Session { pub http: reqwest::Client, pub server: String, pub token: String, pub user: User }

#[allow(deprecated)] // ring has no post-quantum key exchange; fine for a spike
fn provider() -> rustls::crypto::CryptoProvider { rustls::crypto::ring::default_provider() }

pub fn http() -> reqwest::Client {
    let roots = rustls::RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.to_vec() };
    let tls = rustls::ClientConfig::builder_with_provider(std::sync::Arc::new(provider()))
        .with_safe_default_protocol_versions().expect("tls versions").with_root_certificates(roots).with_no_client_auth();
    reqwest::Client::builder().tls_backend_preconfigured(tls).timeout(std::time::Duration::from_secs(15)).build().expect("http client")
}

pub async fn login(http: reqwest::Client, server: &str, email: &str, password: &str) -> Result<Session, Failure> {
    let server = server.trim_end_matches('/').to_owned();
    let response = http.post(format!("{server}/auth/login"))
        .header("Idempotency-Key", format!("spike-{:?}", std::time::SystemTime::now()).replace(|c: char| !c.is_ascii_alphanumeric(), "-"))
        .json(&serde_json::json!({"email": email, "password": password, "client": "native", "device": "slint-spike"}))
        .send().await?;
    if !response.status().is_success() { return Err(format!("Giriş yapılamadı ({})", response.status()).into()); }
    let auth: Auth = response.json().await?;
    Ok(Session { http, server, token: auth.token.ok_or("token yok")?, user: auth.user })
}

impl Session {
    pub async fn put(&self, path: &str, body: &serde_json::Value) -> Result<(), Failure> {
        let key = format!("spike-{:?}", std::time::SystemTime::now()).replace(|c: char| !c.is_ascii_alphanumeric(), "-");
        self.http.put(format!("{}{path}", self.server)).bearer_auth(&self.token).header("Idempotency-Key", key).json(body).send().await?.error_for_status()?;
        Ok(())
    }
    pub async fn get(&self, path: &str) -> Result<serde_json::Value, Failure> {
        Ok(self.http.get(format!("{}{path}", self.server)).bearer_auth(&self.token).send().await?.error_for_status()?.json().await?)
    }
}
