//! The detail of an object (PRD `UX3`–`UX5`, `V10`, T8.4.7): the panel over the screen it was
//! opened from, by address. It reads the object, keeps what is typed apart from what is saved, and
//! follows the object on the live channel: when the user can no longer see it, the panel closes and
//! what it showed is forgotten.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use chrono::Local;
use client_core::api::{Api, ApiError, Change, Failure, Submission};
use client_core::clock::Clock;
use client_core::connection::{Channel, Connection, Notice, Watch};
use client_core::contracts::access::{Explanation, Permission};
use client_core::contracts::error::ErrorCode;
use client_core::contracts::items::{Item, UpdateItemRequest};
use client_core::contracts::notebooks::ProcessPage;
use client_core::i18n::Localization;
use client_core::process;
use client_core::route::{Route, Screen};
use client_ui::detail::{Detail, DetailNote};
use client_ui::shell::AppWindow;
use feature_sharing::SharingPanel;
use slint::{ComponentHandle, Weak};
use tokio::runtime::Handle;
use uuid::Uuid;

use crate::account::Signing;
use crate::navigation::Navigator;

/// The detail panel of a window. Clones share it; use it on the interface thread.
#[derive(Clone)]
pub struct DetailView(Rc<Inner>);

struct Inner {
    window: Weak<AppWindow>,
    navigator: Navigator,
    api: Api,
    runtime: Handle,
    connection: Connection,
    sharing: SharingPanel<AppWindow>,
    localization: Localization,
    clock: Arc<dyn Clock>,
    /// Told which object is shown, once it is read, and when none is.
    watchers: RefCell<Vec<Watcher>>,
    state: RefCell<State>,
}

/// Hears which object the panel shows.
type Watcher = Rc<dyn Fn(Option<Shown>)>;

/// The object the panel shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shown {
    pub id: Uuid,
    pub kind: &'static str,
    pub editable: bool,
    /// The user may move it to the trash: its owner (`V6`, `K4`).
    pub deletable: bool,
}

#[derive(Default)]
struct State {
    id: Option<Uuid>,
    /// As it is saved.
    item: Option<Item>,
    /// The object's channel, followed while it is open.
    watch: Option<Watch>,
    /// Counts the reads, so that an answer to an older one is left.
    read: u64,
    saving: Submission,
    /// The object's process page, once read; `None` inside while it has none (`S1`).
    process: Option<Option<ProcessPage>>,
    opening: Submission,
}

/// The kinds a module adds a part for; another is only an object.
fn kind_of(kind: &str) -> &'static str {
    ["task", "routine", "goal", "tracker", "notebook", "page"]
        .into_iter()
        .find(|known| *known == kind)
        .unwrap_or("")
}

/// What is typed differs from what is saved.
fn differs(item: &Item, title: &str, description: &str) -> bool {
    title.trim() != item.title || description.trim() != item.description.as_deref().unwrap_or("")
}

impl DetailView {
    /// Connects the detail panel of `window`. Needs an event loop.
    pub fn start(
        window: &AppWindow,
        navigator: &Navigator,
        signing: &Signing,
        runtime: &Handle,
        sharing: SharingPanel<AppWindow>,
        clock: Arc<dyn Clock>,
    ) -> Result<Self, slint::PlatformError> {
        let view = Self(Rc::new(Inner {
            window: window.as_weak(),
            navigator: navigator.clone(),
            api: signing.api.clone(),
            runtime: runtime.clone(),
            connection: signing.connection.clone(),
            sharing,
            localization: signing.localization.clone(),
            clock,
            watchers: RefCell::default(),
            state: RefCell::default(),
        }));
        let detail = window.global::<Detail<'_>>();
        let weak = Rc::downgrade(&view.0);
        let with = move |run: &dyn Fn(Self)| {
            if let Some(inner) = weak.upgrade() {
                run(Self(inner));
            }
        };
        let on = with.clone();
        detail.on_open(move |id| {
            on(&|view| match Uuid::parse_str(&id) {
                Ok(id) => view.open(id),
                Err(_) => view.forget(),
            });
        });
        let on = with.clone();
        detail.on_closed(move || on(&|view| view.forget()));
        let on = with.clone();
        detail.on_edited(move |title, description| on(&|view| view.edited(&title, &description)));
        let on = with.clone();
        detail.on_save(move || on(&|view| view.save()));
        let on = with.clone();
        detail.on_retry(move || on(&|view| view.read()));
        let on = with.clone();
        detail.on_people(move || {
            on(&|view| {
                if let Some(id) = view.0.state.borrow().id {
                    view.0.sharing.open(id);
                }
            });
        });
        let on = with.clone();
        detail.on_discarded(move || on(&|view| view.discard()));
        detail.on_process(move || with(&|view| view.process()));
        view.follow()?;
        Ok(view)
    }

    /// Runs `watch` with the object the panel shows: a module adds its own part (E8.5).
    pub fn when_shown(&self, watch: impl Fn(Option<Shown>) + 'static) {
        self.0.watchers.borrow_mut().push(Rc::new(watch));
    }

    fn tell(&self, shown: Option<Shown>) {
        let watchers = self.0.watchers.borrow().clone();
        for watch in watchers {
            watch(shown);
        }
    }

    fn show(&self, set: impl FnOnce(&Detail<'_>)) {
        if let Some(window) = self.0.window.upgrade() {
            set(&window.global::<Detail<'_>>());
        }
    }

    fn open(&self, id: Uuid) {
        {
            let mut state = self.0.state.borrow_mut();
            if state.id == Some(id) {
                return;
            }
            state.id = Some(id);
            state.item = None;
            state.saving = Submission::default();
            state.process = None;
            state.opening = Submission::default();
            state.watch = Some(self.0.connection.watch(Channel::Item(id)));
        }
        self.clear();
        self.tell(None);
        self.read();
    }

    /// Empties the panel: nothing of the object stays (`V10`).
    fn clear(&self) {
        self.show(|detail| {
            detail.set_kind("".into());
            detail.set_heading("".into());
            detail.set_title("".into());
            detail.set_description("".into());
            detail.set_editable(false);
            detail.set_dirty(false);
            detail.set_saving(false);
            detail.set_failed(false);
            detail.set_note(DetailNote::None);
            detail.set_has_process(false);
            detail.set_process_known(false);
            detail.set_process_exists(false);
            detail.set_process_line("".into());
            detail.set_process_busy(false);
            detail.set_process_failed(false);
        });
    }

    /// The panel closed: the object is not followed any more and is forgotten.
    fn forget(&self) {
        {
            let mut state = self.0.state.borrow_mut();
            state.id = None;
            state.item = None;
            state.watch = None;
            state.process = None;
            state.read += 1;
        }
        self.clear();
        self.tell(None);
        self.show(|detail| detail.set_loading(false));
    }

    fn read(&self) {
        let (id, read) = {
            let mut state = self.0.state.borrow_mut();
            let Some(id) = state.id else {
                return;
            };
            state.read += 1;
            (id, state.read)
        };
        self.show(|detail| {
            detail.set_loading(true);
            detail.set_failed(false);
        });
        let api = self.0.api.clone();
        let task = self.0.runtime.spawn(async move {
            let item_path = format!("/items/{id}");
            let explanation_path = format!("/access/items/{id}/explanation");
            let process_path = format!("/items/{id}/process-page");
            let (item, explanation, process) = tokio::join!(
                api.get::<Item>(&item_path, &[]),
                api.get::<Explanation>(&explanation_path, &[]),
                api.get::<ProcessPage>(&process_path, &[]),
            );
            // An object without a page answers 404; another failure only leaves the line out.
            let process = match process {
                Ok(page) => Some(Some(page)),
                Err(error) if matches!(error.failure, Failure::Server(ErrorCode::NotFound)) => {
                    Some(None)
                }
                Err(_) => None,
            };
            Ok::<_, ApiError>((item?, explanation?, process))
        });
        self.wait(task, move |view, answer| {
            if view.0.state.borrow().read != read {
                return;
            }
            match answer {
                Ok((item, explanation, process)) => {
                    view.0.state.borrow_mut().process = process;
                    view.loaded(item, &explanation);
                }
                Err(_) => view.show(|detail| {
                    detail.set_loading(false);
                    detail.set_failed(true);
                }),
            }
        });
    }

    fn loaded(&self, item: Item, explanation: &Explanation) {
        // Who may change it is the server's to say.
        let editable =
            explanation.permissions.contains(&Permission::Edit) && item.deleted_at.is_none();
        self.show(|detail| {
            detail.set_loading(false);
            detail.set_kind(item.kind.as_str().into());
            detail.set_heading(item.title.as_str().into());
            detail.set_title(item.title.as_str().into());
            detail.set_description(item.description.as_deref().unwrap_or_default().into());
            detail.set_editable(editable);
            detail.set_dirty(false);
        });
        let shown = Shown {
            id: item.id,
            kind: kind_of(&item.kind),
            editable,
            deletable: explanation.permissions.contains(&Permission::Delete)
                && item.deleted_at.is_none(),
        };
        self.0.state.borrow_mut().item = Some(item);
        self.show_process();
        self.tell(Some(shown));
    }

    /// The process part: the last line, and opening or making the page (`S1`, `S3`).
    fn show_process(&self) {
        let state = self.0.state.borrow();
        let has = state
            .item
            .as_ref()
            .is_some_and(|item| process::has_page(&item.kind) && item.deleted_at.is_none());
        let today = self.0.clock.now().with_timezone(&Local).date_naive();
        let language = self.0.localization.current().language;
        let line = state
            .process
            .as_ref()
            .and_then(|page| page.as_ref())
            .and_then(|page| page.latest.as_ref())
            .map(|line| process::line_text(line, today, language))
            .unwrap_or_default();
        let known = state.process.is_some();
        let exists = matches!(state.process, Some(Some(_)));
        drop(state);
        self.show(|detail| {
            detail.set_has_process(has);
            detail.set_process_known(known);
            detail.set_process_exists(exists);
            detail.set_process_line(line.into());
        });
    }

    /// Opens the page on Defterler; without one, makes it first: the first note goes there (`S1`).
    fn process(&self) {
        let (id, page) = {
            let state = self.0.state.borrow();
            let Some(id) = state.id else {
                return;
            };
            (id, state.process.clone().flatten())
        };
        if let Some(page) = page {
            self.open_page(page.page.item.id);
            return;
        }
        if self
            .0
            .window
            .upgrade()
            .is_some_and(|window| window.global::<Detail<'_>>().get_process_busy())
        {
            return;
        }
        self.show(|detail| {
            detail.set_process_busy(true);
            detail.set_process_failed(false);
        });
        let api = self.0.api.clone();
        let mut submission = std::mem::take(&mut self.0.state.borrow_mut().opening);
        let task = self.0.runtime.spawn(async move {
            let change = Change::post(format!("/items/{id}/process-page"));
            let answer = api.submit::<ProcessPage>(&mut submission, change).await;
            (submission, answer)
        });
        self.wait(task, move |view, (submission, answer)| {
            if view.0.state.borrow().id != Some(id) {
                return;
            }
            view.show(|detail| detail.set_process_busy(false));
            match answer {
                Ok(page) => {
                    let page_id = page.page.item.id;
                    {
                        let mut state = view.0.state.borrow_mut();
                        state.process = Some(Some(page));
                        state.opening = Submission::default();
                    }
                    view.show_process();
                    view.open_page(page_id);
                }
                Err(_) => {
                    // The same note is tried again with the same key.
                    view.0.state.borrow_mut().opening = submission;
                    view.show(|detail| detail.set_process_failed(true));
                }
            }
        });
    }

    fn open_page(&self, page: Uuid) {
        let address = Route {
            screen: Screen::Notebooks,
            detail: Some(page),
        }
        .address();
        self.0.navigator.follow(&address);
    }

    fn edited(&self, title: &str, description: &str) {
        let dirty = self
            .0
            .state
            .borrow()
            .item
            .as_ref()
            .is_some_and(|item| differs(item, title, description));
        self.show(|detail| {
            detail.set_dirty(dirty);
            detail.set_note(DetailNote::None);
        });
    }

    fn save(&self) {
        let Some(window) = self.0.window.upgrade() else {
            return;
        };
        let detail = window.global::<Detail<'_>>();
        let (title, description) = (detail.get_title(), detail.get_description());
        let Some(id) = self.0.state.borrow().id else {
            return;
        };
        if title.trim().is_empty() {
            detail.set_note(DetailNote::Failed);
            return;
        }
        detail.set_saving(true);
        detail.set_note(DetailNote::None);
        let request = UpdateItemRequest {
            title: Some(title.trim().to_owned()),
            description: Some(description.trim().to_owned()),
        };
        let api = self.0.api.clone();
        let mut submission = std::mem::take(&mut self.0.state.borrow_mut().saving);
        let task = self.0.runtime.spawn(async move {
            let change = Change::patch(format!("/items/{id}")).json(&request);
            let answer = api.submit::<Item>(&mut submission, change).await;
            (submission, answer)
        });
        self.wait(task, move |view, (submission, answer)| {
            if view.0.state.borrow().id != Some(id) {
                return;
            }
            view.0.state.borrow_mut().saving = submission;
            match answer {
                Ok(item) => {
                    view.show(|detail| {
                        detail.set_saving(false);
                        detail.set_heading(item.title.as_str().into());
                        detail.set_note(DetailNote::Saved);
                        detail.set_dirty(false);
                    });
                    let mut state = view.0.state.borrow_mut();
                    state.item = Some(item);
                    // The next change is a new one.
                    state.saving = Submission::default();
                }
                Err(_) => view.show(|detail| {
                    detail.set_saving(false);
                    detail.set_note(DetailNote::Failed);
                }),
            }
        });
    }

    /// The changes go: the fields show what is saved again.
    fn discard(&self) {
        let item = self.0.state.borrow().item.clone();
        self.show(|detail| {
            detail.set_dirty(false);
            detail.set_note(DetailNote::None);
            if let Some(item) = &item {
                detail.set_title(item.title.as_str().into());
                detail.set_description(item.description.as_deref().unwrap_or_default().into());
            }
        });
    }

    /// Listens to the connection while the window lives.
    fn follow(&self) -> Result<(), slint::PlatformError> {
        let mut notices = self.0.connection.notices();
        let weak = Rc::downgrade(&self.0);
        // The notices come from the runtime; they are handled on the interface thread.
        let (sender, mut receiver) = tokio::sync::mpsc::unbounded_channel();
        self.0.runtime.spawn(async move {
            while let Some(notice) = notices.next().await {
                if sender.send(notice).is_err() {
                    return;
                }
            }
        });
        slint::spawn_local(async move {
            while let Some(notice) = receiver.recv().await {
                let Some(inner) = weak.upgrade() else {
                    return;
                };
                Self(inner).noticed(notice);
            }
        })
        .map(drop)
        .map_err(|error| slint::PlatformError::Other(error.to_string()))
    }

    fn noticed(&self, notice: Notice) {
        let open = self.0.state.borrow().id;
        match notice {
            Notice::AccessLost(id) if open == Some(id) => {
                // Gone at once, with whatever was typed (`V10`).
                self.forget();
                self.0.navigator.close_detail();
            }
            Notice::RefreshAll if open.is_some() && !self.dirty() => self.read(),
            _ => {}
        }
    }

    fn dirty(&self) -> bool {
        self.0
            .window
            .upgrade()
            .is_some_and(|window| window.global::<Detail<'_>>().get_dirty())
    }

    fn wait<T: Send + 'static>(
        &self,
        task: tokio::task::JoinHandle<T>,
        then: impl FnOnce(&Self, T) + 'static,
    ) {
        let weak = Rc::downgrade(&self.0);
        let spawned = slint::spawn_local(async move {
            let Ok(answer) = task.await else {
                return;
            };
            if let Some(inner) = weak.upgrade() {
                then(&Self(inner), answer);
            }
        });
        if let Err(error) = spawned {
            tracing::error!(%error, "a detail request could not wait for its answer");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(description: Option<&str>) -> Item {
        serde_json::from_value(serde_json::json!({
            "id": "0198f0a0-0000-7000-8000-0000000000a1", "kind": "task", "title": "Kitap oku",
            "description": description, "owner": { "type": "user", "user_id": "0198f0a0-0000-7000-8000-000000000001" },
            "team_visibility": null, "created_by": "0198f0a0-0000-7000-8000-000000000001",
            "created_at": "2026-12-17T08:00:00Z", "updated_at": "2026-12-17T08:00:00Z",
            "last_touched_at": "2026-12-17T08:00:00Z", "archived_at": null, "deleted_at": null
        }))
        .unwrap()
    }

    #[test]
    fn only_a_real_change_is_unsaved() {
        assert!(!differs(&item(None), "Kitap oku", ""));
        assert!(!differs(&item(None), " Kitap oku ", " "));
        assert!(differs(&item(None), "Kitap oku", "Her gün 20 sayfa"));
        assert!(differs(&item(Some("Her gün")), "Kitap oku", ""));
        assert!(differs(&item(None), "Kitap", ""));
    }
}
