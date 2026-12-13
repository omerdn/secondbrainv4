//! What the server knows, kept in memory for the screens (T8.2.5, ARCHITECTURE §10.3).
//!
//! - A screen describes what it needs as a [`Query`] and [observes](Store::observe) it. The store
//!   asks the server, shares one request between everybody who wants the same, and keeps the
//!   answer current for as long as someone observes it.
//! - [`Store::submit`] sends a change. It can show the expected result at once
//!   ([`Mutation::edit`]); if the change fails, the edit is taken back.
//! - Live events and reconnects mark queries as out of date ([`Topic`]). Only observed ones are
//!   asked for again, and none while the app is not visible.
//! - Data lives only here: nothing is written to disk (ADR-0003), an unobserved query is forgotten
//!   after [`KEPT_UNUSED`], and everything is forgotten when the session changes.
//!
//! [`Store::observe`] and [`Store::submit`] may be used on the interface thread: requests, parsing
//! and waiting happen on the tokio runtime the store was started in, and [`Observer::changed`] can
//! be awaited on any executor. No timer runs while there is nothing to retry or to forget.

mod entry;
mod mutation;
mod query;

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::time::Duration;

use serde::de::DeserializeOwned;
use tokio::runtime::Handle;
use tokio::sync::{Notify, watch};
use tokio::time::{Instant, sleep, sleep_until};

pub use mutation::Mutation;
pub use query::{Query, Topic};

use crate::api::{Api, ApiError, Submission};
use crate::connection::{Connection, Notice};
use crate::session::{SessionState, Token};
use entry::{AnyEntry, Entry};
use query::Key;

/// How long an answer nobody observes is kept, so that going back shows it at once.
pub const KEPT_UNUSED: Duration = Duration::from_secs(60);
/// A screen that opens does not ask again for an answer younger than this.
const FRESH: Duration = Duration::from_secs(5);
/// Waits before a failed read is tried again. The user has not been told of a failure until then.
const RETRIES: [Duration; 2] = [Duration::from_secs(1), Duration::from_secs(3)];
/// Asked to wait longer than this, the store reports the failure instead.
const LONGEST_WAIT: Duration = Duration::from_secs(10);

/// What can be put in the store: any type of `contracts` that is read from the server.
pub trait Data: DeserializeOwned + Clone + PartialEq + Send + Sync + 'static {}
impl<T: DeserializeOwned + Clone + PartialEq + Send + Sync + 'static> Data for T {}

/// Where a query stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    /// First request; nothing to show yet.
    Loading,
    /// The data is current as far as we know.
    Ready,
    /// The data is shown while a newer answer is on its way.
    Refreshing,
    /// The last request failed. Data from before may still be there, unless the server said that
    /// the user may no longer see it.
    Failed(ApiError),
}

/// A query at one moment. `data` is the same `Arc` as before if its content did not change.
#[derive(Debug)]
pub struct Snapshot<T> {
    /// The answer, with the edits of changes that are being sent.
    pub data: Option<Arc<T>>,
    /// Where the query stands.
    pub status: Status,
}

impl<T> Clone for Snapshot<T> {
    fn clone(&self) -> Self {
        Self {
            data: self.data.clone(),
            status: self.status.clone(),
        }
    }
}

/// The store; clones share everything.
#[derive(Clone)]
pub struct Store(Arc<Inner>);

struct Inner {
    api: Api,
    runtime: Handle,
    entries: Mutex<Entries>,
    /// Wakes the housekeeping task to plan anew.
    plan: Arc<Notify>,
    numbers: AtomicU64,
}

struct Entries {
    /// Whose data this is.
    owner: Option<Token>,
    visible: bool,
    map: HashMap<Key, Box<dyn AnyEntry>>,
}

impl Store {
    /// Starts with nothing. Follows the session of `api` and the notices of `connection`. Needs a
    /// tokio runtime, which then does the work.
    pub fn start(api: Api, connection: &Connection) -> Self {
        let runtime = Handle::current();
        let plan = Arc::new(Notify::new());
        let session = api.session().subscribe();
        let inner = Arc::new(Inner {
            entries: Mutex::new(Entries {
                owner: api.session().token(),
                visible: true,
                map: HashMap::new(),
            }),
            api,
            runtime: runtime.clone(),
            plan: Arc::clone(&plan),
            numbers: AtomicU64::new(0),
        });
        runtime.spawn(housekeeping(Arc::downgrade(&inner), plan, session));
        let (store, mut notices) = (Arc::downgrade(&inner), connection.notices());
        runtime.spawn(async move {
            while let Some(notice) = notices.next().await {
                let Some(inner) = store.upgrade() else {
                    return;
                };
                inner.on_notice(notice);
            }
        });
        Self(inner)
    }

    /// Follows `query` until the returned value is dropped. What is already known is there at once;
    /// it is asked for again if it may be out of date.
    pub fn observe<T: Data>(&self, query: &Query<T>) -> Observer<T> {
        let key = query.key();
        let mut entries = self.0.lock();
        let visible = entries.visible;
        let entry = entries
            .map
            .entry(key.clone())
            .or_insert_with(|| Box::new(Entry::new(query.clone(), self.0.number())));
        let (id, state) = typed::<T>(entry.as_mut()).observe(FRESH);
        // Asked for even when not visible: there would be nothing to show later.
        entry.refresh(&self.0, visible || !entry.has_data());
        Observer {
            store: Arc::clone(&self.0),
            key,
            id,
            state,
        }
    }

    /// Marks everything about these topics as out of date, after something that the live channel
    /// does not report.
    pub fn invalidate(&self, topics: &[Topic]) {
        self.0.invalidate(|entry| entry.concerns(topics));
    }

    /// Whether the user can see the app. While hidden, nothing is refreshed; what changed in the
    /// meantime is asked for when it is visible again.
    pub fn set_visible(&self, visible: bool) {
        let mut entries = self.0.lock();
        entries.visible = visible;
        for entry in entries.map.values_mut() {
            entry.refresh(&self.0, visible);
        }
    }

    /// Sends a change, showing its edits at once. Whatever the outcome, the edited queries are then
    /// asked for again; until the answer is there, the edits of a successful change stay.
    ///
    /// The change is sent to the end even if the returned future is dropped. `submission` works as
    /// in [`Api::submit`]: keep it as long as the form or button.
    pub async fn submit<R: DeserializeOwned + Send + 'static>(
        &self,
        submission: &mut Submission,
        mutation: Mutation,
    ) -> Result<R, ApiError> {
        let Mutation {
            change,
            edits,
            topics,
        } = mutation;
        let key = submission.key_for(&change);
        let number = self.0.number();
        let edited: Vec<Key> = edits.iter().map(|edit| edit.key.clone()).collect();
        {
            let mut entries = self.0.lock();
            for edit in edits {
                if let Some(entry) = entries.map.get_mut(&edit.key) {
                    (edit.apply)(entry.as_mut(), number);
                }
            }
        }
        let inner = Arc::clone(&self.0);
        let sent = self.0.runtime.spawn(async move {
            let result = inner.api.send_change(change, &key).await;
            // Unless the server certainly refused it, the change may have been applied.
            let applied = !matches!(&result, Err(error) if error.is_refusal());
            inner.settle(number, result.is_ok());
            inner.invalidate(|entry| {
                edited.contains(&entry.key()) || (applied && entry.concerns(&topics))
            });
            result
        });
        // Only fails when the runtime is shutting down.
        let result = sent.await.unwrap_or_else(|_| Err(ApiError::network()));
        submission.answered(&result);
        result
    }
}

/// A followed query. Dropping it tells the store that the data is not needed here any more.
#[must_use = "the query is followed only while this lives"]
pub struct Observer<T: Data> {
    store: Arc<Inner>,
    key: Key,
    id: u64,
    state: watch::Receiver<Snapshot<T>>,
}

impl<T: Data> Observer<T> {
    /// The query now.
    pub fn snapshot(&mut self) -> Snapshot<T> {
        self.state.borrow_and_update().clone()
    }

    /// Waits until [`snapshot`](Self::snapshot) has something new. `false`: the session has
    /// changed and this observer is over; the data is gone.
    pub async fn changed(&mut self) -> bool {
        self.state.changed().await.is_ok()
    }

    /// Asks again: the user pressed "retry" or pulled to refresh.
    pub fn refresh(&self) {
        let mut entries = self.store.lock();
        if let Some(entry) = entries.entry(&self.key, self.id) {
            entry.mark_stale();
            entry.refresh(&self.store, true);
        }
    }
}

impl<T: Data> Drop for Observer<T> {
    fn drop(&mut self) {
        let mut entries = self.store.lock();
        if let Some(entry) = entries.entry(&self.key, self.id)
            && entry.release()
        {
            self.store.plan.notify_one();
        }
    }
}

impl Entries {
    /// The entry, unless it was forgotten and created anew since.
    fn entry(&mut self, key: &Key, id: u64) -> Option<&mut Box<dyn AnyEntry>> {
        self.map.get_mut(key).filter(|entry| entry.id() == id)
    }

    fn clear(&mut self) {
        for (_, mut entry) in self.map.drain() {
            entry.forget();
        }
    }
}

impl Inner {
    /// Every access goes through here, so nobody ever sees the data of an earlier session.
    fn lock(&self) -> MutexGuard<'_, Entries> {
        let mut entries = self.entries.lock().unwrap_or_else(PoisonError::into_inner);
        let token = self.api.session().token();
        if entries.owner != token {
            entries.owner = token;
            entries.clear();
        }
        entries
    }

    fn number(&self) -> u64 {
        self.numbers.fetch_add(1, Ordering::Relaxed)
    }

    fn invalidate(self: &Arc<Self>, concerns: impl Fn(&dyn AnyEntry) -> bool) {
        let mut entries = self.lock();
        let visible = entries.visible;
        for entry in entries.map.values_mut() {
            if concerns(entry.as_ref()) {
                entry.mark_stale();
                entry.refresh(self, visible);
            }
        }
    }

    fn on_notice(self: &Arc<Self>, notice: Notice) {
        match notice {
            Notice::Event(event) => {
                let topics = query::topics_of(&event);
                self.invalidate(|entry| entry.concerns(&topics));
            }
            Notice::RefreshAll => {
                let mut entries = self.lock();
                let visible = entries.visible;
                for entry in entries.map.values_mut() {
                    // A request from before the break may never be answered.
                    entry.abort();
                    entry.mark_stale();
                    entry.refresh(self, visible);
                }
            }
            // V10: the content goes at once, not when the server has answered.
            Notice::AccessLost(item) => {
                let mut entries = self.lock();
                let visible = entries.visible;
                for entry in entries.map.values_mut() {
                    if entry.concerns(&[Topic::Item(item)]) {
                        entry.forget();
                    } else if entry.lists_items() {
                        entry.mark_stale();
                    }
                    entry.refresh(self, visible);
                }
            }
        }
    }

    fn settle(&self, edit: u64, applied: bool) {
        for entry in self.lock().map.values_mut() {
            entry.settle(edit, applied);
        }
    }

    /// Forgets what nobody has used for a while. Returns when to look again.
    fn sweep(&self) -> Option<Instant> {
        let mut entries = self.lock();
        let now = Instant::now();
        let due = |entry: &dyn AnyEntry| entry.unused_since().map(|since| since + KEPT_UNUSED);
        entries.map.retain(|_, entry| {
            let keep = due(entry.as_ref()).is_none_or(|due| due > now);
            if !keep {
                entry.abort();
            }
            keep
        });
        entries
            .map
            .values()
            .filter_map(|entry| due(entry.as_ref()))
            .min()
    }
}

impl Drop for Inner {
    fn drop(&mut self) {
        self.plan.notify_one();
    }
}

/// Reads until there is an answer or a failure worth showing, then hands it to the entry.
async fn fetch<T: Data>(store: Weak<Inner>, query: Query<T>, number: u64) {
    let key = query.key();
    let mut waits = RETRIES.into_iter();
    let Some(api) = store.upgrade().map(|inner| inner.api.clone()) else {
        return;
    };
    let result = loop {
        let result = api.get::<T>(query.path(), &query.params()).await;
        let Err(error) = &result else {
            break result;
        };
        let Some(wait) = waits.next().filter(|_| error.is_retryable()) else {
            break result;
        };
        let wait = error.retry_after.map_or(wait, |asked| asked.max(wait));
        let wanted = store.upgrade().is_some_and(|inner| {
            let entries = inner.lock();
            entries
                .map
                .get(&key)
                .is_some_and(|entry| entry.is_observed())
        });
        if wait > LONGEST_WAIT || !wanted {
            break result;
        }
        sleep(wait).await;
    };
    let Some(inner) = store.upgrade() else {
        return;
    };
    let mut entries = inner.lock();
    let visible = entries.visible;
    if let Some(entry) = entries.map.get_mut(&key)
        && typed::<T>(entry.as_mut()).finish(number, result)
    {
        entry.refresh(&inner, visible);
    }
}

/// Forgets the old user's data as soon as the session changes, and unused data when it is time.
async fn housekeeping(
    store: Weak<Inner>,
    plan: Arc<Notify>,
    mut session: watch::Receiver<SessionState>,
) {
    loop {
        let Some(next) = store.upgrade().map(|inner| inner.sweep()) else {
            return;
        };
        let due = async {
            match next {
                Some(time) => sleep_until(time).await,
                None => std::future::pending().await,
            }
        };
        tokio::select! {
            () = plan.notified() => {}
            changed = session.changed() => if changed.is_err() { return },
            () = due => {}
        }
    }
}

/// A key holds the type, so an entry found with it always has that type.
#[allow(clippy::expect_used)]
fn typed<T: Data>(entry: &mut dyn AnyEntry) -> &mut Entry<T> {
    let entry: &mut dyn std::any::Any = entry;
    entry.downcast_mut().expect("the key holds the type")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::Platform;
    use crate::connection::Timing;
    use crate::session::Session;

    fn known(store: &Store) -> usize {
        store.0.lock().map.len()
    }

    /// Nobody calls the store in between: the housekeeping does it by itself.
    #[tokio::test(start_paused = true)]
    async fn unused_data_is_forgotten_after_a_while() {
        let api = Api::new("http://127.0.0.1:9", Platform::MacOs, Session::new()).unwrap();
        let connection = Connection::start(api.clone(), Timing::default());
        let store = Store::start(api, &connection);
        let numbers: Query<Vec<u8>> = Query::new("/numbers");
        let used = store.observe(&Query::<Vec<u8>>::new("/used"));
        let first = store.observe(&numbers);
        let second = store.observe(&numbers);
        drop(first);
        sleep(KEPT_UNUSED * 2).await;
        assert_eq!(known(&store), 2);

        drop(second);
        sleep(KEPT_UNUSED / 2).await;
        // Looked at again: the time starts anew.
        drop(store.observe(&numbers));
        sleep(KEPT_UNUSED - Duration::from_secs(1)).await;
        assert_eq!(known(&store), 2);
        sleep(Duration::from_secs(2)).await;
        assert_eq!(known(&store), 1);
        drop(used);
    }
}
