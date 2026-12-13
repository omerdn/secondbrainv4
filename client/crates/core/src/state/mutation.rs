//! A change and what it does to the data on screen.

use super::entry::AnyEntry;
use super::query::Key;
use super::{Data, Query, Topic, typed};
use crate::api::Change;

/// A [`Change`] for [`Store::submit`](super::Store::submit).
pub struct Mutation {
    pub(super) change: Change,
    pub(super) edits: Vec<Edit>,
    pub(super) topics: Vec<Topic>,
}

/// Puts the edit of change number … on an entry.
type ApplyTo = Box<dyn FnOnce(&mut dyn AnyEntry, u64) + Send>;

pub(super) struct Edit {
    pub(super) key: Key,
    pub(super) apply: ApplyTo,
}

impl Mutation {
    /// A change that nothing on screen shows until the server has answered.
    pub fn new(change: Change) -> Self {
        Self {
            change,
            edits: Vec::new(),
            topics: Vec::new(),
        }
    }

    /// Shows the expected result at once, if `query` is in use.
    ///
    /// `edit` is applied again to every newer answer until the change is confirmed, and that answer
    /// may already contain the change. So it must say how things are afterwards ("done is true",
    /// "this row is gone"), not how they change ("flip done", "add one").
    pub fn edit<T: Data>(
        mut self,
        query: &Query<T>,
        edit: impl Fn(&mut T) + Send + Sync + 'static,
    ) -> Self {
        self.edits.push(Edit {
            key: query.key(),
            apply: Box::new(move |entry, number| typed::<T>(entry).edit(number, Box::new(edit))),
        });
        self
    }

    /// What is out of date after the change. The edited queries need not be named.
    pub fn affects(mut self, topics: impl IntoIterator<Item = Topic>) -> Self {
        self.topics.extend(topics);
        self
    }
}
