//! The archive, the trash and saved views (T8.7.8, PRD `N4`, `F1`–`F3`). The screens are
//! `ui/slint/features/collections`.
//!
//! - [`ShelfPanel`]: the archive and the trash; items come back with one press, and an item in the
//!   trash is deleted for good only after the word is typed.
//! - [`ViewsPanel`]: the filter over everything the user can see, saved views and the ones
//!   pinned to the sidebar.
//!
//! Everything here runs on the interface thread; the [`Store`] does the waiting.

use std::rc::{Rc, Weak as RcWeak};
use std::sync::Arc;

use client_core::clock::Clock;
use client_core::i18n::Localization;
use client_core::state::{Data, Query, Status, Store};
use slint::{JoinHandle, ModelRc, VecModel};
use uuid::Uuid;

mod shelf;
mod views;

pub use shelf::ShelfPanel;
pub use views::ViewsPanel;

/// What the screens need from the app.
#[derive(Clone)]
pub struct Surroundings {
    pub store: Store,
    pub localization: Localization,
    pub clock: Arc<dyn Clock>,
    /// Opens an item in the detail panel.
    pub opened: Rc<dyn Fn(Uuid)>,
}

/// A read that is followed, and what it gave.
pub(crate) struct Followed<T> {
    pub(crate) data: Option<Arc<T>>,
    pub(crate) status: Option<Status>,
    pub(crate) handle: Option<JoinHandle<()>>,
}

impl<T> Default for Followed<T> {
    fn default() -> Self {
        Self {
            data: None,
            status: None,
            handle: None,
        }
    }
}

impl<T> Followed<T> {
    pub(crate) fn stop(&mut self) {
        if let Some(handle) = self.handle.take() {
            handle.abort();
        }
        *self = Self::default();
    }

    /// It is read and there is nothing yet.
    pub(crate) fn loading(&self) -> bool {
        self.data.is_none() && !self.failed()
    }

    /// It could not be read and there is nothing to show.
    pub(crate) fn failed(&self) -> bool {
        self.data.is_none() && matches!(self.status, Some(Status::Failed(_)))
    }
}

/// Follows `query` and calls `arrived` with each snapshot while `owner` lives.
pub(crate) fn follow<O: 'static, T: Data>(
    store: &Store,
    query: &Query<T>,
    owner: RcWeak<O>,
    arrived: impl Fn(&Rc<O>, Status, Option<Arc<T>>) + 'static,
) -> Option<JoinHandle<()>> {
    let mut observer = store.observe(query);
    let started = slint::spawn_local(async move {
        loop {
            let snapshot = observer.snapshot();
            let Some(owner) = owner.upgrade() else {
                return;
            };
            arrived(&owner, snapshot.status, snapshot.data);
            drop(owner);
            if !observer.changed().await {
                return;
            }
        }
    });
    match started {
        Ok(handle) => Some(handle),
        Err(error) => {
            tracing::error!(%error, "a list cannot be followed");
            None
        }
    }
}

pub(crate) fn spawn(work: impl std::future::Future<Output = ()> + 'static) {
    if let Err(error) = slint::spawn_local(work) {
        tracing::error!(%error, "a change cannot start");
    }
}

pub(crate) fn rows<T: Clone + 'static>(rows: impl Iterator<Item = T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(rows.collect::<Vec<_>>()))
}
