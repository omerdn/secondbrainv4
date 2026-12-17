//! Changes and their idempotency keys (ADR-0003, ARCHITECTURE §10.2).

use reqwest::Method;
use serde::Serialize;
use uuid::Uuid;

use super::ApiError;

/// One request that changes something. It can only be sent through a [`Submission`], which is what
/// gives it an idempotency key.
#[derive(Clone, PartialEq, Eq)]
pub struct Change {
    pub(super) method: Method,
    pub(super) path: String,
    pub(super) query: Vec<(&'static str, String)>,
    pub(super) body: Option<Vec<u8>>,
}

impl Change {
    /// `POST`: create something or run an action.
    pub fn post(path: impl Into<String>) -> Self {
        Self::new(Method::POST, path)
    }

    /// `PUT`: set something as a whole.
    pub fn put(path: impl Into<String>) -> Self {
        Self::new(Method::PUT, path)
    }

    /// `PATCH`: change some fields.
    pub fn patch(path: impl Into<String>) -> Self {
        Self::new(Method::PATCH, path)
    }

    /// `DELETE`.
    pub fn delete(path: impl Into<String>) -> Self {
        Self::new(Method::DELETE, path)
    }

    fn new(method: Method, path: impl Into<String>) -> Self {
        Self {
            method,
            path: path.into(),
            query: Vec::new(),
            body: None,
        }
    }

    /// Adds `name=value` to the address; the value is encoded when it is sent.
    pub fn query(mut self, name: &'static str, value: impl Into<String>) -> Self {
        self.query.push((name, value.into()));
        self
    }

    /// Sets the JSON body.
    pub fn json(mut self, body: &impl Serialize) -> Self {
        // The contract types are plain data, which always serialises. An empty body would be
        // refused by the server, not applied half.
        self.body = Some(serde_json::to_vec(body).unwrap_or_default());
        self
    }
}

/// What one form or button is sending; keep it as long as the form.
///
/// Sending the same change again after it failed reuses the key: if the first attempt did reach the
/// server, the repeat gets the stored result instead of being applied twice. Other content, or a
/// change the server certainly refused, is a new operation and gets a new key. (The server answers
/// a repeated key with the stored refusal for 24 hours, even if the reason is gone by then.)
#[derive(Default)]
pub struct Submission {
    pending: Option<(Change, String)>,
}

impl Submission {
    /// Nothing sent yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// The key for sending `change` now.
    pub(crate) fn key_for(&mut self, change: &Change) -> String {
        match &self.pending {
            Some((pending, key)) if pending == change => key.clone(),
            _ => {
                let key = Uuid::new_v4().to_string();
                self.pending = Some((change.clone(), key.clone()));
                key
            }
        }
    }

    /// If the change was applied or refused, the next one is a new operation.
    pub(crate) fn answered<T>(&mut self, result: &Result<T, ApiError>) {
        if !matches!(result, Err(error) if !error.is_refusal()) {
            self.pending = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_same_unsettled_change_reuses_the_key() {
        let mut submission = Submission::new();
        let rename = Change::patch("/items/1").json(&"a");
        let key = submission.key_for(&rename);
        assert_eq!(submission.key_for(&rename), key);

        let other_body = submission.key_for(&Change::patch("/items/1").json(&"b"));
        assert_ne!(other_body, key);
        let other_path = submission.key_for(&Change::patch("/items/2").json(&"b"));
        assert_ne!(other_path, other_body);
        assert_ne!(
            submission.key_for(&Change::put("/items/2").json(&"b")),
            other_path
        );

        let key = submission.key_for(&rename);
        submission.answered(&Ok(()));
        assert_ne!(submission.key_for(&rename), key);
    }
}
