//! One query in the store: the last answer, the edits on top of it, and who is looking.

use std::any::Any;
use std::sync::Arc;
use std::time::Duration;

use contracts::error::ErrorCode;
use tokio::sync::watch;
use tokio::task::AbortHandle;
use tokio::time::Instant;

use super::query::Key;
use super::{Data, Inner, Query, Snapshot, Status, Topic, fetch};
use crate::api::ApiError;

pub(super) struct Entry<T> {
    /// Tells this entry from an earlier one for the same query.
    id: u64,
    query: Query<T>,
    /// What the server said, without our edits.
    answer: Option<Arc<T>>,
    answered_at: Option<Instant>,
    edits: Vec<Edit<T>>,
    shown: watch::Sender<Snapshot<T>>,
    observers: usize,
    unused_since: Option<Instant>,
    /// The answer, or the one on its way, is out of date.
    stale: bool,
    fetching: Option<Fetching>,
}

struct Fetching {
    number: u64,
    task: AbortHandle,
}

struct Edit<T> {
    number: u64,
    apply: Box<dyn Fn(&mut T) + Send + Sync>,
    stage: Stage,
}

/// An edit stays until an answer is there that was asked for after the change had been applied.
/// Removing it earlier would show the old state for a moment.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Stage {
    /// The change is being sent.
    Sent,
    /// The server has applied the change.
    Applied,
    /// And the answer on its way contains it.
    Confirming,
}

/// An entry whatever its type.
pub(super) trait AnyEntry: Any + Send {
    fn id(&self) -> u64;
    fn key(&self) -> Key;
    fn has_data(&self) -> bool;
    fn concerns(&self, topics: &[Topic]) -> bool;
    /// Whether it shows several objects, any of which could be the one that is gone.
    fn lists_items(&self) -> bool;
    fn is_observed(&self) -> bool;
    /// An observer has left; whether it was the last one.
    fn release(&mut self) -> bool;
    fn unused_since(&self) -> Option<Instant>;
    fn mark_stale(&mut self);
    /// Asks the server if that is needed, someone is looking and it is not being asked already.
    fn refresh(&mut self, store: &Arc<Inner>, visible: bool);
    /// Gives up the request on its way.
    fn abort(&mut self);
    /// Drops the content at once, also for those who are looking.
    fn forget(&mut self);
    /// The change behind an edit was applied, or it failed and the edit is taken back.
    fn settle(&mut self, edit: u64, applied: bool);
}

impl<T: Data> Entry<T> {
    pub(super) fn new(query: Query<T>, id: u64) -> Self {
        Self {
            id,
            query,
            answer: None,
            answered_at: None,
            edits: Vec::new(),
            shown: watch::Sender::new(Snapshot {
                data: None,
                status: Status::Loading,
            }),
            observers: 0,
            unused_since: None,
            stale: true,
            fetching: None,
        }
    }

    pub(super) fn observe(&mut self, fresh: Duration) -> (u64, watch::Receiver<Snapshot<T>>) {
        self.observers += 1;
        self.unused_since = None;
        if self.answered_at.is_some_and(|at| at.elapsed() >= fresh) {
            self.stale |= self.fetching.is_none();
        }
        (self.id, self.shown.subscribe())
    }

    pub(super) fn edit(&mut self, number: u64, apply: Box<dyn Fn(&mut T) + Send + Sync>) {
        self.edits.push(Edit {
            number,
            apply,
            stage: Stage::Sent,
        });
        self.show(None);
    }

    /// Takes the result of request `number`. Returns whether it was out of date on arrival.
    pub(super) fn finish(&mut self, number: u64, result: Result<T, ApiError>) -> bool {
        if self.fetching.as_ref().map(|it| it.number) != Some(number) {
            return false;
        }
        self.fetching = None;
        let again = self.stale;
        match result {
            Ok(answer) => {
                self.answer = Some(Arc::new(answer));
                self.answered_at = Some(Instant::now());
                self.edits.retain(|edit| edit.stage != Stage::Confirming);
                self.show(Some(Status::Ready));
            }
            Err(error) => {
                self.stale = true;
                if matches!(
                    error.code(),
                    Some(ErrorCode::NotFound | ErrorCode::Forbidden)
                ) {
                    self.answer = None;
                    self.edits.clear();
                }
                self.show(Some(Status::Failed(error)));
            }
        }
        again
    }

    /// Publishes the answer with the edits on it, if that changes anything for the observers.
    fn show(&mut self, status: Option<Status>) {
        let mut data = self.answer.clone();
        if let Some(data) = &mut data
            && !self.edits.is_empty()
        {
            let data = Arc::make_mut(data);
            for edit in &self.edits {
                (edit.apply)(data);
            }
        }
        self.shown.send_if_modified(|shown| {
            let same_data = shown.data == data;
            if !same_data {
                shown.data = data;
            }
            let same_status = status.as_ref().is_none_or(|status| *status == shown.status);
            if let Some(status) = status {
                shown.status = status;
            }
            !(same_data && same_status)
        });
    }
}

impl<T: Data> AnyEntry for Entry<T> {
    fn id(&self) -> u64 {
        self.id
    }

    fn key(&self) -> Key {
        self.query.key()
    }

    fn has_data(&self) -> bool {
        self.answer.is_some()
    }

    fn concerns(&self, topics: &[Topic]) -> bool {
        self.query.topics().iter().any(|it| topics.contains(it))
    }

    fn lists_items(&self) -> bool {
        let lists = |topic: &Topic| matches!(topic, Topic::Items | Topic::Kind(_));
        self.query.topics().iter().any(lists)
    }

    fn is_observed(&self) -> bool {
        self.observers > 0
    }

    fn release(&mut self) -> bool {
        self.observers = self.observers.saturating_sub(1);
        if self.observers == 0 {
            self.unused_since = Some(Instant::now());
        }
        self.observers == 0
    }

    fn unused_since(&self) -> Option<Instant> {
        self.unused_since
    }

    fn mark_stale(&mut self) {
        self.stale = true;
    }

    fn refresh(&mut self, store: &Arc<Inner>, visible: bool) {
        if !self.stale || self.observers == 0 || !visible || self.fetching.is_some() {
            return;
        }
        self.stale = false;
        for edit in &mut self.edits {
            if edit.stage == Stage::Applied {
                edit.stage = Stage::Confirming;
            }
        }
        let number = store.number();
        let task = fetch(Arc::downgrade(store), self.query.clone(), number);
        self.fetching = Some(Fetching {
            number,
            task: store.runtime.spawn(task).abort_handle(),
        });
        self.show(Some(if self.answer.is_some() {
            Status::Refreshing
        } else {
            Status::Loading
        }));
    }

    fn abort(&mut self) {
        if let Some(fetching) = self.fetching.take() {
            fetching.task.abort();
            self.stale = true;
        }
    }

    fn forget(&mut self) {
        self.abort();
        self.stale = true;
        self.answer = None;
        self.answered_at = None;
        self.edits.clear();
        self.show(Some(Status::Loading));
    }

    fn settle(&mut self, edit: u64, applied: bool) {
        if applied {
            for it in self.edits.iter_mut().filter(|it| it.number == edit) {
                it.stage = Stage::Applied;
            }
        } else {
            let before = self.edits.len();
            self.edits.retain(|it| it.number != edit);
            if self.edits.len() != before {
                self.show(None);
            }
        }
    }
}
