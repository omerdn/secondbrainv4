//! What the client logs (T8.2.3). Alone in its file: the subscriber is global, because `tracing`
//! remembers per process whether anybody listens.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::io::Write;
use std::sync::{Arc, Mutex};

use client_core::api::{Api, Change, Platform, Submission};
use client_core::connection::{Connection, ConnectionState, Timing};
use client_core::session::{Session, Token};
use client_testing::server::{HANG_UP, answer, serve};
use serde_json::{Value, json};
use tracing_subscriber::util::SubscriberInitExt;

#[derive(Clone, Default)]
struct Log(Arc<Mutex<Vec<u8>>>);

impl Write for Log {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Everything is logged, the HTTP library's own trace lines included.
#[tokio::test]
async fn logs_hold_no_token_and_nothing_personal() {
    let log = Log::default();
    let writer = log.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_max_level(tracing_subscriber::filter::LevelFilter::TRACE)
        .with_writer(move || writer.clone())
        .finish();
    // Also takes what libraries write through the `log` crate.
    subscriber.init();

    let secret_answer =
        json!({ "error": { "code": "conflict", "message": "s3cret-message" } }).to_string();
    let (origin, received) = serve(&[
        answer(409, &secret_answer),
        HANG_UP.to_owned(),
        answer(400, ""),
    ])
    .await;
    let api = Api::new(&origin, Platform::MacOs, Session::new()).unwrap();
    api.session().sign_in(Token::new("s3cret-token"));
    let change = Change::post("/items/s3cret-id").json(&json!({ "title": "s3cret-title" }));
    let result: Result<Value, _> = api.submit(&mut Submission::new(), change).await;
    assert!(result.is_err());
    assert!(
        api.get::<Value>("/search", &[("q", "s3cret-query")])
            .await
            .is_err()
    );
    assert!(
        received.lock().unwrap()[0]
            .0
            .contains("Bearer s3cret-token")
    );

    // The handshake of the live channel carries the token as well.
    let connection = Connection::start(api, Timing::default());
    let mut state = connection.state();
    state
        .wait_for(|state| *state != ConnectionState::Starting)
        .await
        .unwrap();

    let text = String::from_utf8(log.0.lock().unwrap().clone()).unwrap();
    assert!(
        text.contains("request failed") && text.contains("items"),
        "{text}"
    );
    assert!(!text.contains("s3cret"), "{text}");
}
