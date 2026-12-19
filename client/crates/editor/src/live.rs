//! A page open for editing with others (T8.6.4, ARCHITECTURE §9, §10.2): the page's `/collab`
//! channel ([`CollabLink`]), the protocol ([`Collab`]) and the view ([`PageView`]) together.
//!
//! - The page can be changed only while the channel is in step with the server and the person may
//!   edit it (`V10`); otherwise it is only to read, with the selection still moving.
//! - A drop makes the page read-only until the channel is back; what was typed before is sent
//!   then (`BP4`). Others' cursors go with the drop and come back with the channel.
//! - Losing access closes the channel and the page at once (`V10`), from the channel itself or
//!   from the live events ([`LivePage::access_lost`]).

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use client_core::api::Api;
use client_core::collab::{CollabEvent, CollabLink, CollabTiming};
use slint::{ComponentHandle, Global};
use tokio::runtime::Handle;
use uuid::Uuid;

use client_ui::editor::PageEditor;

use crate::collab::{Collab, Me, Peer};
use crate::document::Page;
use crate::view::{Change, PageView};

/// Yjs forgets a cursor not renewed within 30 seconds.
const RENEW: Duration = Duration::from_secs(15);

/// Where the page's channel is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LiveState {
    /// Opening, or catching up with the server: only to read.
    Connecting,
    /// In step with the server.
    Live,
    /// The channel dropped; a new one is on its way. Only to read.
    Reconnecting,
    /// The person can no longer see the page: it is closed (`V10`).
    AccessLost,
    /// The session is over: it is closed.
    SessionEnded,
}

type Told = Rc<dyn Fn(LiveState)>;
type Seen = Rc<dyn Fn(&[Peer])>;

/// A page open with its channel; closes the channel when dropped.
pub struct LivePage<W: ComponentHandle> {
    inner: Rc<Inner<W>>,
}

struct Inner<W: ComponentHandle> {
    view: PageView<W>,
    link: CollabLink,
    collab: RefCell<Collab>,
    state: Cell<LiveState>,
    may_edit: Cell<bool>,
    renew: slint::Timer,
    told: RefCell<Option<Told>>,
    seen: RefCell<Option<Seen>>,
}

impl<W> LivePage<W>
where
    W: ComponentHandle + 'static,
    for<'a> PageEditor<'a>: Global<'a, W>,
{
    /// Opens page `id` in `view` as `me`; `may_edit` is what the person's access allows.
    ///
    /// # Errors
    /// When the interface's event loop is not there to listen.
    pub fn open(
        view: &PageView<W>,
        api: &Api,
        runtime: &Handle,
        id: Uuid,
        me: Me,
        may_edit: bool,
    ) -> Result<Self, slint::PlatformError> {
        Self::open_with(
            view,
            api,
            runtime,
            id,
            me,
            may_edit,
            CollabTiming::default(),
        )
    }

    /// [`open`](Self::open) with other waits (tests).
    ///
    /// # Errors
    /// When the interface's event loop is not there to listen.
    pub fn open_with(
        view: &PageView<W>,
        api: &Api,
        runtime: &Handle,
        id: Uuid,
        me: Me,
        may_edit: bool,
        timing: CollabTiming,
    ) -> Result<Self, slint::PlatformError> {
        // The sync fills an empty page: nothing is shown that the server does not have.
        let page = Page::new();
        let collab = Collab::new(&page, me);
        view.open(page);
        view.set_editable(false);
        let mut link = CollabLink::open(api, runtime, id, timing);
        let mut events = link.take_events();
        let live = Self {
            inner: Rc::new(Inner {
                view: view.clone(),
                link,
                collab: RefCell::new(collab),
                state: Cell::new(LiveState::Connecting),
                may_edit: Cell::new(may_edit),
                renew: slint::Timer::default(),
                told: RefCell::new(None),
                seen: RefCell::new(None),
            }),
        };
        let weak = Rc::downgrade(&live.inner);
        view.on_change(move |change| {
            if let Some(inner) = weak.upgrade() {
                Self { inner }.changed(change);
            }
        });
        let weak = Rc::downgrade(&live.inner);
        slint::spawn_local(async move {
            while let Some(event) = events.recv().await {
                let Some(inner) = weak.upgrade() else {
                    return;
                };
                Self { inner }.event(event);
            }
        })
        .map_err(|error| slint::PlatformError::Other(error.to_string()))?;
        Ok(live)
    }

    /// Where the channel is.
    #[must_use]
    pub fn state(&self) -> LiveState {
        self.inner.state.get()
    }

    /// Calls `told` whenever the state changes.
    pub fn on_state(&self, told: impl Fn(LiveState) + 'static) {
        *self.inner.told.borrow_mut() = Some(Rc::new(told));
    }

    /// Calls `seen` with everyone else who has the page open, whenever that changes (`Y9`).
    pub fn on_peers(&self, seen: impl Fn(&[Peer]) + 'static) {
        *self.inner.seen.borrow_mut() = Some(Rc::new(seen));
    }

    /// What the person's access allows now, as the server last said.
    pub fn set_may_edit(&self, may_edit: bool) {
        self.inner.may_edit.set(may_edit);
        self.update_editable();
    }

    /// The network is back or the app is in front again: a dropped channel tries at once.
    pub fn retry(&self) {
        self.inner.link.retry();
    }

    /// The live events say the page is out of sight: close it now (`V10`).
    pub fn access_lost(&self) {
        self.close(LiveState::AccessLost);
    }

    fn event(&self, event: CollabEvent) {
        if matches!(
            self.inner.state.get(),
            LiveState::AccessLost | LiveState::SessionEnded
        ) {
            return;
        }
        match event {
            CollabEvent::Opened => {
                let frames = self.inner.collab.borrow_mut().opened();
                self.send(frames);
                self.set_state(LiveState::Connecting);
            }
            CollabEvent::Frame(frame) => self.frame(&frame),
            CollabEvent::Dropped => {
                let had_peers = self.inner.collab.borrow_mut().dropped();
                if had_peers {
                    self.inner.view.set_peers(Vec::new());
                    self.tell_peers(&[]);
                }
                self.set_state(LiveState::Reconnecting);
            }
            CollabEvent::AccessLost => self.close(LiveState::AccessLost),
            CollabEvent::SessionEnded => self.close(LiveState::SessionEnded),
        }
    }

    fn frame(&self, frame: &[u8]) {
        let received = self.inner.collab.borrow_mut().receive(frame);
        let changed = !received.updates.is_empty();
        for update in &received.updates {
            if let Err(error) = self.inner.view.receive(update) {
                tracing::warn!(%error, "a page update could not be read");
            }
        }
        self.send(received.replies);
        // Mending what edits made at once broke is this editor's own change (`Editor::receive`).
        if changed {
            let mended = self.inner.collab.borrow_mut().outgoing();
            self.send(mended);
        }
        if changed || received.peers {
            self.show_peers();
        }
        if self.inner.collab.borrow().is_synced() && self.inner.state.get() != LiveState::Live {
            self.set_state(LiveState::Live);
            // Others see where this person is from the start.
            self.changed(Change::Selected);
        }
    }

    fn changed(&self, change: Change) {
        let mut frames = Vec::new();
        {
            let mut collab = self.inner.collab.borrow_mut();
            if change == Change::Edited {
                frames.extend(collab.outgoing());
            }
            let selection = self.inner.view.selection();
            let presence = self
                .inner
                .view
                .with_blocks(|blocks| collab.select(blocks, Some(selection)));
            frames.extend(presence);
        }
        if self.inner.state.get() == LiveState::Live {
            self.send(frames);
        }
        if change == Change::Edited {
            // Others' cursors moved with the letters.
            self.show_peers();
        }
    }

    fn show_peers(&self) {
        let peers = {
            let collab = self.inner.collab.borrow();
            self.inner.view.with_blocks(|blocks| collab.peers(blocks))
        };
        self.tell_peers(&peers);
        self.inner.view.set_peers(peers);
    }

    fn tell_peers(&self, peers: &[Peer]) {
        let seen = self.inner.seen.borrow().clone();
        if let Some(seen) = seen {
            seen(peers);
        }
    }

    fn send(&self, frames: Vec<Vec<u8>>) {
        for frame in frames {
            self.inner.link.send(frame);
        }
    }

    fn close(&self, state: LiveState) {
        self.inner.view.close();
        self.tell_peers(&[]);
        self.set_state(state);
    }

    fn set_state(&self, state: LiveState) {
        if self.inner.state.replace(state) == state {
            return;
        }
        self.update_editable();
        if state == LiveState::Live {
            let weak = Rc::downgrade(&self.inner);
            self.inner
                .renew
                .start(slint::TimerMode::Repeated, RENEW, move || {
                    if let Some(inner) = weak.upgrade()
                        && let Some(frame) = inner.collab.borrow().renew()
                    {
                        inner.link.send(frame);
                    }
                });
        } else {
            // No timer runs while the channel is down (`BP5`).
            self.inner.renew.stop();
        }
        let told = self.inner.told.borrow().clone();
        if let Some(told) = told {
            told(state);
        }
    }

    fn update_editable(&self) {
        let editable = self.inner.state.get() == LiveState::Live && self.inner.may_edit.get();
        if self.inner.view.is_editable() != editable {
            self.inner.view.set_editable(editable);
        }
    }
}

impl<W: ComponentHandle> std::fmt::Debug for LivePage<W> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LivePage")
            .field("state", &self.inner.state.get())
            .finish_non_exhaustive()
    }
}
