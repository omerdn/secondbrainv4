//! A local server that gives scripted answers.
//!
//! For a server that talks over `/ws`, see `crates/core/tests/connection.rs`.

use std::sync::{Arc, Mutex};

use serde_json::json;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

/// Closes the connection without answering.
pub const HANG_UP: &str = "";

/// A received request, as text.
pub struct Received(pub String);

impl Received {
    /// The value of a header.
    pub fn header(&self, name: &str) -> Option<&str> {
        let head = self.0.split("\r\n\r\n").next().unwrap();
        head.lines()
            .skip(1)
            .filter_map(|line| line.split_once(": "))
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value)
    }

    /// What came after the headers.
    pub fn body(&self) -> &str {
        self.0.split_once("\r\n\r\n").unwrap().1
    }
}

pub(crate) async fn read_request(stream: &mut TcpStream) -> Received {
    let mut bytes = Vec::new();
    loop {
        stream.read_buf(&mut bytes).await.unwrap();
        let received = Received(String::from_utf8(bytes.clone()).unwrap());
        if received.0.contains("\r\n\r\n") {
            let length = received
                .header("content-length")
                .map_or(0, |v| v.parse().unwrap());
            if received.body().len() == length {
                return received;
            }
        }
    }
}

/// A complete answer with a JSON body.
pub fn answer(status: u16, body: &str) -> String {
    let length = body.len();
    format!("HTTP/1.1 {status} X\r\nconnection: close\r\ncontent-length: {length}\r\n\r\n{body}")
}

/// An error as the server sends it.
pub fn refusal(status: u16, code: &str) -> String {
    answer(
        status,
        &json!({ "error": { "code": code, "message": "m" } }).to_string(),
    )
}

/// Answers one request per entry and remembers what it got.
pub async fn serve(answers: &[String]) -> (String, Arc<Mutex<Vec<Received>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let received = Arc::new(Mutex::new(Vec::new()));
    let (answers, log) = (answers.to_vec(), received.clone());
    tokio::spawn(async move {
        for answer in answers {
            let (mut stream, _) = listener.accept().await.unwrap();
            let request = read_request(&mut stream).await;
            log.lock().unwrap().push(request);
            stream.write_all(answer.as_bytes()).await.unwrap();
        }
    });
    (origin, received)
}
