//! What to read, and what it is about.

use std::any::TypeId;
use std::borrow::Cow;
use std::marker::PhantomData;

use contracts::ws::Event;
use serde::Deserialize;
use uuid::Uuid;

use super::Data;

/// What data can be about. A live event or a change names topics; every query that has one of them
/// is out of date.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Topic {
    /// One object. Its content is forgotten when the user loses access to it (`V10`).
    Item(Uuid),
    /// All objects of a kind, as in `Item::kind`.
    Kind(Cow<'static, str>),
    /// All objects: search, today, saved views.
    Items,
    /// The notification center.
    Notifications,
    /// Work sessions and invitations to them. `session.timer` is not here: it carries the timer
    /// itself (ARCHITECTURE §10.1), so the sessions feature takes it from the connection.
    Sessions,
    /// The user's own task board: its columns and where the cards are (`G6`). A change to a task
    /// refreshes it through [`Topic::Items`].
    Board,
    /// The tags the user sees and their order. No event says they changed: only the user's own
    /// changes and a reconnect refresh them.
    Tags,
    /// Which extra modules the user may use (`M1`). No event says they changed: the user's own
    /// switch and a reconnect refresh them.
    Modules,
    /// The template gallery (`ŞB1`–`ŞB3`). No event says it changed: the user's own changes and a
    /// reconnect refresh it.
    Templates,
    /// The user's saved views (`F2`). No event says they changed: the user's own changes and a
    /// reconnect refresh them.
    Views,
}

impl Topic {
    /// All objects of `kind`.
    pub fn kind(kind: &'static str) -> Self {
        Self::Kind(Cow::Borrowed(kind))
    }

    /// Everything that may show this object; what the live channel says when it changed.
    pub fn item(id: Uuid, kind: impl Into<Cow<'static, str>>) -> Vec<Self> {
        vec![Self::Item(id), Self::Kind(kind.into()), Self::Items]
    }
}

#[derive(Deserialize)]
struct ItemChanged {
    id: Uuid,
    kind: String,
}

/// What an event says has changed. Events of a newer server mean nothing to this client.
pub(super) fn topics_of(event: &Event) -> Vec<Topic> {
    match event.name.as_str() {
        "item.changed" => match ItemChanged::deserialize(&event.data) {
            Ok(changed) => Topic::item(changed.id, changed.kind),
            Err(_) => Vec::new(),
        },
        "notification.new" | "notification.updated" => vec![Topic::Notifications],
        "session.invitation" => vec![Topic::Sessions],
        "board.changed" => vec![Topic::Board],
        _ => Vec::new(),
    }
}

/// A read request whose answer is a `T`. Equal requests for the same type share one answer, so
/// write each query once, as a function, and use that everywhere.
pub struct Query<T> {
    path: String,
    params: Vec<(&'static str, String)>,
    topics: Vec<Topic>,
    answer: PhantomData<fn() -> T>,
}

impl<T> Clone for Query<T> {
    fn clone(&self) -> Self {
        Self {
            path: self.path.clone(),
            params: self.params.clone(),
            topics: self.topics.clone(),
            answer: PhantomData,
        }
    }
}

impl<T: Data> Query<T> {
    /// Reads `path`, e.g. `/tasks`.
    pub fn new(path: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            params: Vec::new(),
            topics: Vec::new(),
            answer: PhantomData,
        }
    }

    /// Adds a query value; it is encoded later.
    pub fn param(mut self, name: &'static str, value: impl Into<String>) -> Self {
        self.params.push((name, value.into()));
        self
    }

    /// Says what the answer is about. Without a topic only a reconnect or the user refreshes it.
    pub fn about(mut self, topic: Topic) -> Self {
        self.topics.push(topic);
        self
    }

    pub(super) fn path(&self) -> &str {
        &self.path
    }

    pub(super) fn params(&self) -> Vec<(&str, &str)> {
        self.params
            .iter()
            .map(|(name, value)| (*name, value.as_str()))
            .collect()
    }

    pub(super) fn topics(&self) -> &[Topic] {
        &self.topics
    }

    pub(super) fn key(&self) -> Key {
        Key {
            path: self.path.clone(),
            params: self.params.clone(),
            answer: TypeId::of::<T>(),
        }
    }
}

/// What makes two queries the same.
#[derive(Clone, PartialEq, Eq, Hash)]
pub(super) struct Key {
    path: String,
    params: Vec<(&'static str, String)>,
    answer: TypeId,
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    fn topics(name: &str, data: Value) -> Vec<Topic> {
        let name = name.to_owned();
        topics_of(&Event { name, data })
    }

    #[test]
    fn events_name_what_changed() {
        let id = Uuid::new_v4();
        assert_eq!(
            topics("item.changed", json!({ "id": id, "kind": "module:budget" })),
            Topic::item(id, "module:budget")
        );
        for name in ["notification.new", "notification.updated"] {
            assert_eq!(topics(name, json!({ "id": id })), [Topic::Notifications]);
        }
        assert_eq!(topics("session.invitation", json!({})), [Topic::Sessions]);
        assert_eq!(topics("board.changed", json!({})), [Topic::Board]);
    }

    #[test]
    fn what_this_client_does_not_know_changes_nothing() {
        assert_eq!(topics("moon.full", json!({})), []);
        assert_eq!(topics("item.changed", json!({ "id": "x" })), []);
        assert_eq!(topics("item.changed", json!(null)), []);
    }
}
