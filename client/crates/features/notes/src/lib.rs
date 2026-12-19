//! The Defterler screen (T8.6.9, PRD `Y1`–`Y3`, `Y5`–`Y9`, `V2`–`V4`, `V7`). The screen is in
//! `ui/slint/features/notes`; what is worked out without it is in [`client_core::notes`].
//!
//! - The notebook shown is the one the address names, else the last one on this device, else the
//!   default one (`Y6`, `Y7`); a page in the address brings its notebook.
//! - The page itself is edited by the app's editor: [`Surroundings::edit`] opens it with what the
//!   server lets the user do (`V3`, `V4`). Who has it open comes back with [`NotesPanel::present`].
//! - Moving a page asks the server who would gain or lose access first (`Y8`, `V7`); a move of
//!   someone else's page only moves where it shows for the user, so it asks nothing.
//! - A version can be read and restored by whoever may edit (`Y3`).
//!
//! Everything runs on the interface thread; the [`Store`] does the waiting.

mod words;

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use client_core::api::{ApiError, Change, Failure, Nothing, Submission};
use client_core::contracts::access::{AccessPreview, Explanation, Permission, PreviewRequest};
use client_core::contracts::error::ErrorCode;
use client_core::contracts::items::{ItemLink, ItemMembers, Owner, UpdateItemRequest};
use client_core::contracts::notebooks::{
    CreateNotebookRequest, CreatePageRequest, MovePageRequest, Notebook, NotebookSummary, Page,
    PageVersion, PageVersionContent,
};
use client_core::i18n::{Key, Localization};
use client_core::key;
use client_core::notes::{self, Opened, Present};
use client_core::preferences::DevicePreferences;
use client_core::state::{Data, Mutation, Query, Snapshot, Status, Store, Topic};
use client_ui::notes::{MenuEntry, NotebookRow, Notes, PageChip, PageRow, VersionRow};
use client_ui::toasts::{Toast, Toasts};
use slint::{ComponentHandle, Global, JoinHandle, ModelRc, SharedString, VecModel, Weak};
use uuid::Uuid;

/// Follows `query`, giving each snapshot to `put` until it returns `false` or the session ends.
fn follow<T: Data>(
    store: &Store,
    query: &Query<T>,
    put: impl Fn(Snapshot<T>) -> bool + 'static,
) -> Option<JoinHandle<()>> {
    let mut observer = store.observe(query);
    let started = slint::spawn_local(async move {
        loop {
            if !put(observer.snapshot()) {
                return;
            }
            if !observer.changed().await {
                return;
            }
        }
    });
    match started {
        Ok(handle) => Some(handle),
        Err(error) => {
            tracing::error!(%error, "a notebook cannot be followed");
            None
        }
    }
}

fn model<T: Clone + 'static>(rows: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(rows))
}

fn entry(text: impl Into<SharedString>, danger: bool) -> MenuEntry {
    MenuEntry {
        text: text.into(),
        danger,
        ..MenuEntry::default()
    }
}

fn line() -> MenuEntry {
    MenuEntry {
        separator: true,
        ..MenuEntry::default()
    }
}

/// The page cannot be seen: gone, or never the user's to see. The two read the same (`V1`).
fn out_of_sight(status: &Status) -> bool {
    matches!(
        status,
        Status::Failed(error)
            if matches!(error.failure, Failure::Server(ErrorCode::NotFound | ErrorCode::Forbidden))
    )
}

/// Opens a page in the editor, and whether the user may edit it; `None` closes it.
pub type Edit = Rc<dyn Fn(Option<(Uuid, bool)>)>;

/// What the screen needs from the app.
pub struct Surroundings {
    pub store: Store,
    pub localization: Localization,
    pub toasts: Toasts,
    /// Where the last notebook and page are kept (`Y6`).
    pub preferences: DevicePreferences,
    /// Puts a notebook or a page in the address (`Y6`).
    pub show: Rc<dyn Fn(Uuid)>,
    /// Opens a `routune://` address: an object the page is linked to.
    pub follow: Rc<dyn Fn(&str)>,
    /// Opens an object's people and sharing.
    pub share: Rc<dyn Fn(Uuid)>,
    /// Opens the page in the editor, and whether the user may edit it; `None` closes it.
    pub edit: Edit,
}

/// An action of the notebook switch, after the notebooks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SwitchAction {
    New,
    Rename,
    Share,
    Delete,
    /// The line between the notebooks and the actions.
    Nothing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PageAction {
    Rename,
    Move,
    Versions,
    Delete,
}

/// What the name dialog is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Naming {
    NewNotebook,
    NewPage(Uuid),
    Rename(Uuid),
}

/// The open page and what is known of it.
#[derive(Default)]
struct Open {
    id: Option<Uuid>,
    page: Option<Arc<Page>>,
    explanation: Option<Arc<Explanation>>,
    links: Option<Arc<Vec<ItemLink>>>,
    members: Option<Arc<ItemMembers>>,
    loading: bool,
    failed: bool,
    gone: bool,
    /// It came from this device's memory, not from the user: if it is gone, nothing is said.
    remembered: bool,
    /// What the editor was opened with.
    editing: Option<bool>,
    present: Vec<Present>,
    following: Vec<JoinHandle<()>>,
}

#[derive(Default)]
struct State {
    me: Option<Uuid>,
    notebooks: Option<Arc<Vec<NotebookSummary>>>,
    loading: bool,
    failed: bool,
    /// What the address asked for before the notebooks were known.
    asked: Option<Option<Uuid>>,
    current: Option<Uuid>,
    notebook: Option<Arc<Notebook>>,
    notebook_loading: bool,
    open: Open,
    switch_actions: Vec<SwitchAction>,
    page_actions: Vec<PageAction>,
    naming: Option<Naming>,
    move_targets: Vec<Uuid>,
    moving_to: Option<Uuid>,
    deleting: Option<Uuid>,
    versions: Option<Arc<Vec<PageVersion>>>,
    version: Option<i32>,
    following: Vec<JoinHandle<()>>,
    following_notebook: Vec<JoinHandle<()>>,
    following_versions: Vec<JoinHandle<()>>,
}

/// Fills `Notes` and answers it. Clones share the same state.
pub struct NotesPanel<W: ComponentHandle + 'static> {
    inner: Rc<Inner<W>>,
}

impl<W: ComponentHandle + 'static> Clone for NotesPanel<W> {
    fn clone(&self) -> Self {
        Self {
            inner: Rc::clone(&self.inner),
        }
    }
}

struct Inner<W: ComponentHandle + 'static> {
    window: Weak<W>,
    around: Surroundings,
    state: RefCell<State>,
}

impl<W> NotesPanel<W>
where
    W: ComponentHandle + 'static,
    for<'a> Notes<'a>: Global<'a, W>,
{
    /// Connects `Notes` in `window`.
    pub fn attach(window: &W, around: Surroundings) -> Self {
        let panel = Self {
            inner: Rc::new(Inner {
                window: window.as_weak(),
                around,
                state: RefCell::default(),
            }),
        };
        let weak = Rc::downgrade(&panel.inner);
        let with = move |run: &dyn Fn(Self)| {
            if let Some(inner) = weak.upgrade() {
                run(Self { inner });
            }
        };
        let notes = window.global::<Notes<'_>>();
        let on = with.clone();
        notes.on_switched(move |index| on(&|panel| panel.switched(index)));
        let on = with.clone();
        notes.on_choose_page(move |index| on(&|panel| panel.choose_page(index)));
        let on = with.clone();
        notes.on_new_page(move || on(&|panel| panel.new_page()));
        let on = with.clone();
        notes.on_page_action(move |index| on(&|panel| panel.page_action(index)));
        let on = with.clone();
        notes.on_share_page(move || on(&|panel| panel.share_page()));
        let on = with.clone();
        notes.on_open_link(move |index| on(&|panel| panel.open_link(index)));
        let on = with.clone();
        notes.on_named(move |text| on(&|panel| panel.named(&text)));
        let on = with.clone();
        notes.on_move_to(move |index| on(&|panel| panel.move_to(index)));
        let on = with.clone();
        notes.on_confirm_move(move || on(&|panel| panel.confirm_move()));
        let on = with.clone();
        notes.on_confirm_delete(move || on(&|panel| panel.confirm_delete()));
        let on = with.clone();
        notes.on_choose_version(move |index| on(&|panel| panel.choose_version(index)));
        let on = with.clone();
        notes.on_restore(move || on(&|panel| panel.restore()));
        let on = with.clone();
        notes.on_shared(move || on(&|panel| panel.shared()));
        notes.on_retry(move || with(&|panel| panel.retry()));
        panel
    }

    /// Follows the notebooks of `me`, who just signed in.
    pub fn start(&self, me: Uuid) {
        self.close_page();
        {
            let mut state = self.inner.state.borrow_mut();
            let asked = state.asked.take();
            *state = State {
                me: Some(me),
                asked,
                ..State::default()
            };
        }
        self.follow_notebooks();
    }

    /// Who has the open page open now, as the editor says: (user id, name) of each (`Y9`).
    pub fn present(&self, peers: Vec<(Option<String>, String)>) {
        let me = self.me().map(|me| me.to_string()).unwrap_or_default();
        let present = notes::present(
            peers
                .iter()
                .map(|(id, name)| (id.as_deref(), name.as_str())),
            &me,
        );
        self.inner.state.borrow_mut().open.present = present;
        self.show_bar();
    }

    /// What the editor's channel says, like "Bağlanıyor…"; "" while it is live.
    pub fn live_note(&self, note: &str) {
        let note: SharedString = note.into();
        self.with(|notes| notes.set_live_note(note));
    }

    fn me(&self) -> Option<Uuid> {
        self.inner.state.borrow().me
    }

    fn with(&self, set: impl FnOnce(&Notes<'_>)) {
        if let Some(window) = self.inner.window.upgrade() {
            set(&window.global::<Notes<'_>>());
        }
    }

    fn text(&self, key: Key) -> String {
        self.inner
            .around
            .localization
            .current()
            .language
            .text(key)
            .to_owned()
    }

    fn fill(&self, key: Key, values: &[(&str, &str)]) -> String {
        self.inner
            .around
            .localization
            .current()
            .language
            .fill(key, values)
    }

    // The notebooks.

    fn follow_notebooks(&self) {
        {
            let mut state = self.inner.state.borrow_mut();
            for handle in state.following.drain(..) {
                handle.abort();
            }
            state.loading = true;
            state.failed = false;
        }
        let weak = Rc::downgrade(&self.inner);
        let list = follow(
            &self.inner.around.store,
            &notes::notebooks(),
            move |snapshot| {
                let Some(inner) = weak.upgrade() else {
                    return false;
                };
                {
                    let mut state = inner.state.borrow_mut();
                    state.loading = matches!(snapshot.status, Status::Loading);
                    state.failed =
                        matches!(snapshot.status, Status::Failed(_)) && snapshot.data.is_none();
                    if snapshot.data.is_some() {
                        state.notebooks = snapshot.data;
                    }
                }
                Self { inner }.listed();
                true
            },
        );
        self.inner.state.borrow_mut().following.extend(list);
        self.show_list();
    }

    /// The notebooks changed: answer what the address asked for, or keep the one shown if it is
    /// still there.
    fn listed(&self) {
        let asked = {
            let mut state = self.inner.state.borrow_mut();
            if state.notebooks.is_none() {
                None
            } else {
                state.asked.take()
            }
        };
        match asked {
            Some(id) => self.asked(id),
            None => {
                let (listed, current) = {
                    let state = self.inner.state.borrow();
                    (state.notebooks.clone(), state.current)
                };
                if let Some(listed) = listed {
                    let still = current.filter(|id| listed.iter().any(|n| n.item.id == *id));
                    if still.is_none() {
                        let last = self.remembered().notebook;
                        if let Some(id) = notes::pick_notebook(&listed, None, last) {
                            self.choose_notebook(id, false);
                        }
                    }
                }
            }
        }
        self.show_list();
    }

    /// The address names `id` on this screen: a notebook, a page, or nothing (`Y6`).
    pub fn asked(&self, id: Option<Uuid>) {
        let listed = {
            let mut state = self.inner.state.borrow_mut();
            if state.notebooks.is_none() {
                state.asked = Some(id);
                return;
            }
            state.notebooks.clone().unwrap_or_default()
        };
        let (current, open) = {
            let state = self.inner.state.borrow();
            (state.current, state.open.id)
        };
        match id {
            Some(id) if listed.iter().any(|n| n.item.id == id) => {
                if current != Some(id) || open.is_some() {
                    self.choose_notebook(id, false);
                }
            }
            Some(id) => {
                if open != Some(id) {
                    self.open_page(id, false);
                }
                self.with(|notes| notes.set_reading(true));
            }
            None => {
                if current.is_none() {
                    let last = self.remembered();
                    if let Some(id) = notes::pick_notebook(&listed, None, last.notebook) {
                        self.choose_notebook(id, false);
                        if let Some(page) = last.page.filter(|_| last.notebook == Some(id)) {
                            self.open_page(page, true);
                        }
                    }
                }
                self.with(|notes| notes.set_reading(false));
            }
        }
    }

    fn remembered(&self) -> Opened {
        let Some(me) = self.me() else {
            return Opened::default();
        };
        self.inner
            .around
            .preferences
            .current()
            .notebooks
            .get(&me)
            .copied()
            .unwrap_or_default()
    }

    fn remember(&self) {
        let Some(me) = self.me() else {
            return;
        };
        let opened = {
            let state = self.inner.state.borrow();
            Opened {
                notebook: state.current,
                page: state.open.id,
            }
        };
        if self.remembered() != opened {
            self.inner.around.preferences.update(|preferences| {
                preferences.notebooks.insert(me, opened);
            });
        }
    }

    /// Shows notebook `id` and its pages; the open page closes unless `keep_page`.
    fn choose_notebook(&self, id: Uuid, keep_page: bool) {
        let same = self.inner.state.borrow().current == Some(id);
        if !keep_page {
            self.close_page();
        }
        if same {
            self.show_list();
            self.remember();
            return;
        }
        {
            let mut state = self.inner.state.borrow_mut();
            for handle in state.following_notebook.drain(..) {
                handle.abort();
            }
            state.current = Some(id);
            state.notebook = None;
            state.notebook_loading = true;
        }
        let weak = Rc::downgrade(&self.inner);
        let pages = follow(
            &self.inner.around.store,
            &notes::notebook(id),
            move |snapshot| {
                let Some(inner) = weak.upgrade() else {
                    return false;
                };
                {
                    let mut state = inner.state.borrow_mut();
                    if state.current != Some(id) {
                        return false;
                    }
                    state.notebook_loading = matches!(snapshot.status, Status::Loading);
                    if snapshot.data.is_some() {
                        state.notebook = snapshot.data;
                    }
                }
                Self { inner }.show_list();
                true
            },
        );
        self.inner
            .state
            .borrow_mut()
            .following_notebook
            .extend(pages);
        self.remember();
        self.show_list();
    }

    /// The pages shown: the notebook's, and those placed in it for the user (`Y7`).
    fn pages(&self) -> Vec<Page> {
        let state = self.inner.state.borrow();
        state
            .notebook
            .as_ref()
            .map(|notebook| notebook.pages.clone())
            .unwrap_or_default()
    }

    fn summary(&self, id: Uuid) -> Option<NotebookSummary> {
        let state = self.inner.state.borrow();
        state
            .notebooks
            .as_ref()?
            .iter()
            .find(|notebook| notebook.item.id == id)
            .cloned()
    }

    fn owns(&self, owner: Owner) -> bool {
        self.me()
            .is_some_and(|me| owner == Owner::User { user_id: me })
    }

    fn show_list(&self) {
        let (listed, current, loading, failed, notebook_loading, open) = {
            let state = self.inner.state.borrow();
            (
                state.notebooks.clone(),
                state.current,
                state.loading,
                state.failed,
                state.notebook_loading,
                state.open.id,
            )
        };
        let listed = listed.unwrap_or_default();
        let shown = current.and_then(|id| self.summary(id));
        let rows: Vec<NotebookRow> = listed
            .iter()
            .map(|notebook| NotebookRow {
                title: notebook.item.title.as_str().into(),
                shared: notebook.shared,
                is_default: notebook.is_default,
                current: Some(notebook.item.id) == current,
            })
            .collect();
        let mut switcher: Vec<MenuEntry> = listed
            .iter()
            .map(|notebook| {
                let mut row = entry(notebook.item.title.as_str(), false);
                if Some(notebook.item.id) == current {
                    row.shortcut = "✓".into();
                }
                row
            })
            .collect();
        let mut actions = vec![SwitchAction::Nothing, SwitchAction::New];
        switcher.push(line());
        switcher.push(entry(self.text(key!("notebooks.newNotebook")), false));
        if let Some(shown) = &shown
            && self.owns(shown.item.owner)
        {
            actions.extend([SwitchAction::Rename, SwitchAction::Share]);
            switcher.push(entry(self.text(key!("notebooks.renameNotebook")), false));
            switcher.push(entry(self.text(key!("notebooks.share")), false));
            if !shown.is_default {
                actions.push(SwitchAction::Delete);
                switcher.push(entry(self.text(key!("notebooks.delete")), true));
            }
        }
        self.inner.state.borrow_mut().switch_actions = actions;
        let pages: Vec<PageRow> = self
            .pages()
            .iter()
            .map(|page| PageRow {
                title: words::title(&page.item.title, &self.text(key!("notebooks.untitled")))
                    .into(),
                current: Some(page.item.id) == open,
            })
            .collect();
        let title: SharedString = shown
            .as_ref()
            .map(|notebook| notebook.item.title.as_str())
            .unwrap_or_default()
            .into();
        let shared = shown.as_ref().is_some_and(|notebook| notebook.shared);
        self.with(|notes| {
            notes.set_notebooks(model(rows));
            notes.set_notebook_title(title);
            notes.set_notebook_shared(shared);
            notes.set_switcher(model(switcher));
            notes.set_pages(model(pages));
            notes.set_loading(loading);
            notes.set_failed(failed);
            notes.set_pages_loading(notebook_loading);
        });
    }

    fn switched(&self, index: i32) {
        let Ok(index) = usize::try_from(index) else {
            return;
        };
        let listed = self
            .inner
            .state
            .borrow()
            .notebooks
            .clone()
            .unwrap_or_default();
        if let Some(notebook) = listed.get(index) {
            let id = notebook.item.id;
            self.choose_notebook(id, false);
            (self.inner.around.show)(id);
            return;
        }
        let action = self
            .inner
            .state
            .borrow()
            .switch_actions
            .get(index - listed.len())
            .copied();
        let current = self.inner.state.borrow().current;
        match (action, current) {
            (Some(SwitchAction::New), _) => self.ask_name(
                Naming::NewNotebook,
                key!("notebooks.newNotebook"),
                key!("notebooks.create"),
                "",
            ),
            (Some(SwitchAction::Rename), Some(id)) => {
                let title = self.summary(id).map(|n| n.item.title).unwrap_or_default();
                self.ask_name(
                    Naming::Rename(id),
                    key!("notebooks.renameNotebook"),
                    key!("notebooks.save"),
                    &title,
                );
            }
            (Some(SwitchAction::Share), Some(id)) => (self.inner.around.share)(id),
            (Some(SwitchAction::Delete), Some(id)) => {
                let title = self.summary(id).map(|n| n.item.title).unwrap_or_default();
                self.ask_delete(
                    id,
                    &self.fill(key!("notebooks.deleteOf"), &[("title", &title)]),
                );
            }
            _ => {}
        }
    }

    // Pages.

    fn choose_page(&self, index: i32) {
        let Some(page) = usize::try_from(index)
            .ok()
            .and_then(|index| self.pages().get(index).cloned())
        else {
            return;
        };
        let id = page.item.id;
        if self.inner.state.borrow().open.id != Some(id) {
            self.open_page(id, false);
        }
        self.with(|notes| notes.set_reading(true));
        (self.inner.around.show)(id);
    }

    fn new_page(&self) {
        let Some(notebook) = self.inner.state.borrow().current else {
            return;
        };
        self.ask_name(
            Naming::NewPage(notebook),
            key!("notebooks.newPage"),
            key!("notebooks.create"),
            &self.text(key!("notebooks.newPageTitle")),
        );
    }

    fn close_page(&self) {
        let was_open = {
            let mut state = self.inner.state.borrow_mut();
            for handle in state.open.following.drain(..) {
                handle.abort();
            }
            let was = state.open.id.is_some();
            state.open = Open::default();
            was
        };
        if was_open {
            (self.inner.around.edit)(None);
        }
        self.show_page();
    }

    /// Opens page `id`; `remembered` when no one asked for it now.
    fn open_page(&self, id: Uuid, remembered: bool) {
        self.close_page();
        {
            let mut state = self.inner.state.borrow_mut();
            state.open.id = Some(id);
            state.open.loading = true;
            state.open.remembered = remembered;
        }
        let store = self.inner.around.store.clone();
        let mut following = Vec::new();
        let weak = Rc::downgrade(&self.inner);
        following.extend(follow(&store, &notes::page(id), move |snapshot| {
            let Some(inner) = weak.upgrade() else {
                return false;
            };
            let panel = Self { inner };
            if panel.inner.state.borrow().open.id != Some(id) {
                return false;
            }
            panel.page_read(snapshot);
            true
        }));
        let weak = Rc::downgrade(&self.inner);
        following.extend(follow(&store, &notes::explanation(id), move |snapshot| {
            let Some(inner) = weak.upgrade() else {
                return false;
            };
            let panel = Self { inner };
            {
                let mut state = panel.inner.state.borrow_mut();
                if state.open.id != Some(id) {
                    return false;
                }
                if snapshot.data.is_some() {
                    state.open.explanation = snapshot.data;
                }
            }
            panel.edit_if_known();
            panel.show_page();
            true
        }));
        let weak = Rc::downgrade(&self.inner);
        following.extend(follow(&store, &notes::links(id), move |snapshot| {
            let Some(inner) = weak.upgrade() else {
                return false;
            };
            let panel = Self { inner };
            {
                let mut state = panel.inner.state.borrow_mut();
                if state.open.id != Some(id) {
                    return false;
                }
                if snapshot.data.is_some() {
                    state.open.links = snapshot.data;
                }
            }
            panel.show_bar();
            true
        }));
        let weak = Rc::downgrade(&self.inner);
        following.extend(follow(&store, &notes::members(id), move |snapshot| {
            let Some(inner) = weak.upgrade() else {
                return false;
            };
            let panel = Self { inner };
            {
                let mut state = panel.inner.state.borrow_mut();
                if state.open.id != Some(id) {
                    return false;
                }
                if snapshot.data.is_some() {
                    state.open.members = snapshot.data;
                }
            }
            panel.show_bar();
            true
        }));
        self.inner.state.borrow_mut().open.following = following;
        self.show_page();
        self.show_list();
    }

    fn page_read(&self, snapshot: Snapshot<Page>) {
        let gone = out_of_sight(&snapshot.status);
        let remembered = self.inner.state.borrow().open.remembered;
        if gone && remembered {
            // Forgotten without a word: it was this device's memory, not the user's wish.
            self.close_page();
            self.remember();
            return;
        }
        let shown_in = {
            let mut state = self.inner.state.borrow_mut();
            state.open.loading = matches!(snapshot.status, Status::Loading);
            state.open.gone = gone;
            state.open.failed =
                matches!(snapshot.status, Status::Failed(_)) && snapshot.data.is_none();
            if gone {
                state.open.page = None;
            } else if snapshot.data.is_some() {
                state.open.page = snapshot.data;
            }
            state.open.page.as_deref().map(notes::shown_in)
        };
        if gone {
            let editing = self.inner.state.borrow_mut().open.editing.take();
            if editing.is_some() {
                (self.inner.around.edit)(None);
            }
        }
        if let Some(notebook) = shown_in
            && self.inner.state.borrow().current != Some(notebook)
        {
            self.choose_notebook(notebook, true);
        }
        self.edit_if_known();
        self.remember();
        self.show_page();
        self.show_list();
    }

    /// Opens the page in the editor once the server said what the user may do, and again when
    /// that changes.
    fn edit_if_known(&self) {
        let open = {
            let mut state = self.inner.state.borrow_mut();
            let open = &mut state.open;
            let (Some(id), Some(_), Some(explanation)) =
                (open.id, open.page.as_ref(), open.explanation.as_ref())
            else {
                return;
            };
            let may_edit = explanation.permissions.contains(&Permission::Edit);
            if open.editing == Some(may_edit) {
                return;
            }
            open.editing = Some(may_edit);
            (id, may_edit)
        };
        (self.inner.around.edit)(Some(open));
    }

    fn allowed(&self, permission: Permission) -> bool {
        self.inner
            .state
            .borrow()
            .open
            .explanation
            .as_ref()
            .is_some_and(|explanation| explanation.permissions.contains(&permission))
    }

    fn show_page(&self) {
        let (open, title, loading, failed, gone) = {
            let state = self.inner.state.borrow();
            (
                state.open.id.is_some(),
                state
                    .open
                    .page
                    .as_ref()
                    .map(|page| page.item.title.clone())
                    .unwrap_or_default(),
                state.open.loading,
                state.open.failed,
                state.open.gone,
            )
        };
        let mut menu = Vec::new();
        let mut actions = Vec::new();
        if open {
            if self.allowed(Permission::Edit) {
                actions.push(PageAction::Rename);
                menu.push(entry(self.text(key!("notebooks.rename")), false));
            }
            actions.extend([PageAction::Move, PageAction::Versions]);
            menu.push(entry(self.text(key!("notebooks.move")), false));
            menu.push(entry(self.text(key!("notebooks.versions.title")), false));
            if self.allowed(Permission::Delete) {
                actions.push(PageAction::Delete);
                menu.push(entry(self.text(key!("notebooks.delete")), true));
            }
        }
        self.inner.state.borrow_mut().page_actions = actions;
        let can_share = self.allowed(Permission::Share);
        let title = words::title(&title, &self.text(key!("notebooks.untitled")));
        self.with(|notes| {
            notes.set_page_open(open);
            notes.set_page_title(title.into());
            notes.set_page_loading(loading);
            notes.set_page_failed(failed);
            notes.set_page_gone(gone);
            notes.set_page_menu(model(menu));
            notes.set_can_share(can_share);
        });
        self.show_bar();
    }

    /// The page's bar (`Y9`): its links, its people, who is here.
    fn show_bar(&self) {
        let language = self.inner.around.localization.current().language;
        let (chips, people, present) = {
            let state = self.inner.state.borrow();
            let chips: Vec<PageChip> = state
                .open
                .links
                .as_deref()
                .map(|links| {
                    links
                        .iter()
                        .map(|link| PageChip {
                            kind: words::kind(&link.item.kind, language).into(),
                            title: link.item.title.as_str().into(),
                        })
                        .collect()
                })
                .unwrap_or_default();
            let (people, present) =
                words::people(state.me, state.open.members.as_deref(), &state.open.present);
            (chips, people, present)
        };
        self.with(|notes| {
            notes.set_links(model(chips));
            notes.set_people(model(people));
            notes.set_present(model(present));
        });
    }

    fn share_page(&self) {
        if let Some(id) = self.inner.state.borrow().open.id {
            (self.inner.around.share)(id);
        }
    }

    fn open_link(&self, index: i32) {
        let link = {
            let state = self.inner.state.borrow();
            usize::try_from(index).ok().and_then(|index| {
                state
                    .open
                    .links
                    .as_deref()
                    .and_then(|links| links.get(index))
                    .map(|link| (link.item.kind.clone(), link.item.id))
            })
        };
        if let Some(address) = link.and_then(|(kind, id)| notes::address_of(&kind, id)) {
            (self.inner.around.follow)(&address);
        }
    }

    fn page_action(&self, index: i32) {
        let action = usize::try_from(index)
            .ok()
            .and_then(|index| self.inner.state.borrow().page_actions.get(index).copied());
        let Some((id, title)) = ({
            let state = self.inner.state.borrow();
            state
                .open
                .page
                .as_ref()
                .map(|page| (page.item.id, page.item.title.clone()))
        }) else {
            return;
        };
        match action {
            Some(PageAction::Rename) => self.ask_name(
                Naming::Rename(id),
                key!("notebooks.renamePage"),
                key!("notebooks.save"),
                &title,
            ),
            Some(PageAction::Move) => self.ask_move(),
            Some(PageAction::Versions) => self.list_versions(id),
            Some(PageAction::Delete) => {
                self.ask_delete(
                    id,
                    &self.fill(key!("notebooks.deletePage"), &[("title", &title)]),
                );
            }
            None => {}
        }
    }

    // Names.

    fn ask_name(&self, naming: Naming, title: Key, action: Key, start: &str) {
        self.inner.state.borrow_mut().naming = Some(naming);
        let (title, action) = (self.text(title), self.text(action));
        let start: SharedString = start.into();
        self.with(|notes| {
            notes.set_name_title(title.into());
            notes.set_name_action(action.into());
            notes.set_name_start(start);
            notes.set_name_error(SharedString::new());
            notes.set_name_busy(false);
            notes.set_naming(true);
        });
    }

    fn named(&self, text: &str) {
        let title = text.trim().to_owned();
        let Some(naming) = self.inner.state.borrow().naming else {
            return;
        };
        if let Some(problem) = words::name_problem(&title) {
            let problem = self.text(problem);
            self.with(|notes| notes.set_name_error(problem.into()));
            return;
        }
        self.with(|notes| {
            notes.set_name_busy(true);
            notes.set_name_error(SharedString::new());
        });
        match naming {
            Naming::NewNotebook => {
                let mutation =
                    Mutation::new(Change::post("/notebooks").json(&CreateNotebookRequest {
                        title,
                        description: None,
                    }))
                    .affects([Topic::kind("notebook")]);
                self.send(
                    mutation,
                    |panel, answer: Result<NotebookSummary, ApiError>| {
                        panel.after_name(answer.map(|made| {
                            let id = made.item.id;
                            panel.choose_notebook(id, false);
                            (panel.inner.around.show)(id);
                        }));
                    },
                );
            }
            Naming::NewPage(notebook) => {
                let mutation = Mutation::new(
                    Change::post(format!("/notebooks/{notebook}/pages"))
                        .json(&CreatePageRequest { title }),
                )
                .affects([Topic::Item(notebook), Topic::kind("page")]);
                self.send(mutation, |panel, answer: Result<Page, ApiError>| {
                    panel.after_name(answer.map(|made| {
                        let id = made.item.id;
                        panel.open_page(id, false);
                        panel.with(|notes| notes.set_reading(true));
                        (panel.inner.around.show)(id);
                    }));
                });
            }
            Naming::Rename(id) => {
                let mutation = Mutation::new(Change::patch(format!("/items/{id}")).json(
                    &UpdateItemRequest {
                        title: Some(title),
                        description: None,
                    },
                ))
                .affects(Topic::item(id, "notebook"))
                .affects([Topic::kind("page"), Topic::kind("notebook")]);
                self.send(mutation, |panel, answer: Result<Nothing, ApiError>| {
                    panel.after_name(answer.map(|_| ()));
                });
            }
        }
    }

    fn after_name(&self, answer: Result<(), ApiError>) {
        match answer {
            Ok(()) => {
                self.inner.state.borrow_mut().naming = None;
                self.with(|notes| {
                    notes.set_name_busy(false);
                    notes.set_naming(false);
                });
            }
            Err(error) => {
                tracing::warn!(area = "notes", code = ?error.failure, "a name was not saved");
                let problem = self.text(words::refusal(&error));
                self.with(|notes| {
                    notes.set_name_busy(false);
                    notes.set_name_error(problem.into());
                });
            }
        }
    }

    // Moving (`Y8`).

    fn owns_page(&self) -> bool {
        let owner = self
            .inner
            .state
            .borrow()
            .open
            .page
            .as_ref()
            .map(|page| page.item.owner);
        owner.is_some_and(|owner| self.owns(owner))
    }

    fn ask_move(&self) {
        let owns = self.owns_page();
        let (targets, rows) = {
            let state = self.inner.state.borrow();
            let (Some(listed), Some(page), Some(me)) =
                (state.notebooks.as_ref(), state.open.page.as_ref(), state.me)
            else {
                return;
            };
            let targets = notes::move_targets(listed, page, me, owns);
            let rows: Vec<NotebookRow> = targets
                .iter()
                .filter_map(|id| listed.iter().find(|n| n.item.id == *id))
                .map(|notebook| NotebookRow {
                    title: notebook.item.title.as_str().into(),
                    shared: notebook.shared,
                    is_default: notebook.is_default,
                    current: false,
                })
                .collect();
            (targets, rows)
        };
        self.inner.state.borrow_mut().move_targets = targets;
        let hint = self.text(if owns {
            key!("notebooks.moveHintOwner")
        } else {
            key!("notebooks.moveHintPlacement")
        });
        self.with(|notes| {
            notes.set_move_targets(model(rows));
            notes.set_move_hint(hint.into());
            notes.set_move_busy(false);
            notes.set_move_failed(false);
            notes.set_moving(true);
        });
    }

    fn move_to(&self, index: i32) {
        let target = usize::try_from(index)
            .ok()
            .and_then(|index| self.inner.state.borrow().move_targets.get(index).copied());
        let (Some(target), Some(page)) = (target, self.inner.state.borrow().open.id) else {
            return;
        };
        self.inner.state.borrow_mut().moving_to = Some(target);
        if !self.owns_page() {
            // Only where it shows for the user: nobody gains or loses anything (`Y7`).
            self.confirm_move();
            return;
        }
        self.with(|notes| {
            notes.set_move_busy(true);
            notes.set_move_failed(false);
        });
        let request = PreviewRequest::MovePage {
            page_id: page,
            notebook_id: target,
        };
        let mutation = Mutation::new(Change::post("/access/preview").json(&request));
        self.send(mutation, |panel, answer: Result<AccessPreview, ApiError>| {
            match answer {
                Ok(preview) if preview.items.is_empty() && preview.losing.is_empty() => {
                    panel.confirm_move();
                }
                Ok(preview) => {
                    let name = |person: &client_core::contracts::access::PreviewPerson| {
                        SharedString::from(person.display_name.clone().unwrap_or_default())
                    };
                    let gaining: Vec<SharedString> = preview.people.iter().map(name).collect();
                    let losing: Vec<SharedString> =
                        preview.losing_people.iter().map(name).collect();
                    panel.with(|notes| {
                        notes.set_move_busy(false);
                        notes.set_moving(false);
                        notes.set_gaining(model(gaining));
                        notes.set_losing(model(losing));
                        notes.set_warning(true);
                    });
                }
                Err(error) => {
                    tracing::warn!(area = "notes", code = ?error.failure, "a move was not previewed");
                    panel.with(|notes| {
                        notes.set_move_busy(false);
                        notes.set_move_failed(true);
                    });
                }
            }
        });
    }

    fn confirm_move(&self) {
        let (Some(target), Some(page)) = ({
            let state = self.inner.state.borrow();
            (state.moving_to, state.open.id)
        }) else {
            return;
        };
        self.with(|notes| {
            notes.set_move_busy(true);
            notes.set_move_failed(false);
        });
        let from = self.inner.state.borrow().current;
        let mut mutation = Mutation::new(Change::put(format!("/pages/{page}/notebook")).json(
            &MovePageRequest {
                notebook_id: target,
            },
        ))
        .affects(Topic::item(page, "page"))
        .affects([Topic::Item(target), Topic::kind("page"), Topic::Items]);
        if let Some(from) = from {
            mutation = mutation.affects([Topic::Item(from)]);
        }
        self.send(
            mutation,
            move |panel, answer: Result<Nothing, ApiError>| match answer {
                Ok(_) => {
                    panel.inner.state.borrow_mut().moving_to = None;
                    panel.with(|notes| {
                        notes.set_move_busy(false);
                        notes.set_moving(false);
                        notes.set_warning(false);
                    });
                    let title = panel
                        .summary(target)
                        .map(|n| n.item.title)
                        .unwrap_or_default();
                    panel.choose_notebook(target, true);
                    let moved = panel.fill(key!("notebooks.moved"), &[("notebook", &title)]);
                    panel.inner.around.toasts.show(Toast::done(moved));
                }
                Err(error) => {
                    tracing::warn!(area = "notes", code = ?error.failure, "a page was not moved");
                    panel.with(|notes| {
                        notes.set_move_busy(false);
                        notes.set_move_failed(true);
                    });
                }
            },
        );
    }

    // Deleting.

    fn ask_delete(&self, id: Uuid, message: &str) {
        self.inner.state.borrow_mut().deleting = Some(id);
        let message: SharedString = message.into();
        self.with(|notes| {
            notes.set_delete_message(message);
            notes.set_delete_busy(false);
            notes.set_deleting(true);
        });
    }

    fn confirm_delete(&self) {
        let Some(id) = self.inner.state.borrow().deleting else {
            return;
        };
        self.with(|notes| notes.set_delete_busy(true));
        let mutation = Mutation::new(Change::delete(format!("/items/{id}")))
            .affects(Topic::item(id, "page"))
            .affects([Topic::kind("notebook"), Topic::Items]);
        self.send(mutation, move |panel, answer: Result<Nothing, ApiError>| {
            panel.inner.state.borrow_mut().deleting = None;
            panel.with(|notes| {
                notes.set_delete_busy(false);
                notes.set_deleting(false);
            });
            match answer {
                Ok(_) => {
                    let (open, current) = {
                        let state = panel.inner.state.borrow();
                        (state.open.id, state.current)
                    };
                    if open == Some(id) {
                        panel.close_page();
                        panel.with(|notes| notes.set_reading(false));
                        if let Some(current) = current {
                            (panel.inner.around.show)(current);
                        }
                    }
                    if current == Some(id) {
                        panel.inner.state.borrow_mut().current = None;
                    }
                    panel.remember();
                }
                Err(error) => {
                    tracing::warn!(area = "notes", code = ?error.failure, "nothing was deleted");
                    let problem = panel.text(words::refusal(&error));
                    panel.inner.around.toasts.show(Toast::failed(problem));
                }
            }
        });
    }

    // Versions (`Y3`).

    fn list_versions(&self, id: Uuid) {
        {
            let mut state = self.inner.state.borrow_mut();
            for handle in state.following_versions.drain(..) {
                handle.abort();
            }
            state.versions = None;
            state.version = None;
        }
        let may_restore = self.allowed(Permission::Edit);
        self.with(|notes| {
            notes.set_versions(model(Vec::new()));
            notes.set_versions_loading(true);
            notes.set_versions_failed(false);
            notes.set_version_chosen(-1);
            notes.set_version_text(SharedString::new());
            notes.set_may_restore(may_restore);
            notes.set_restore_failed(false);
            notes.set_restoring(false);
            notes.set_listing_versions(true);
        });
        let weak = Rc::downgrade(&self.inner);
        let listing = follow(
            &self.inner.around.store,
            &notes::versions(id),
            move |snapshot| {
                let Some(inner) = weak.upgrade() else {
                    return false;
                };
                let panel = Self { inner };
                let locale = panel.inner.around.localization.current();
                let loading = matches!(snapshot.status, Status::Loading);
                let failed =
                    matches!(snapshot.status, Status::Failed(_)) && snapshot.data.is_none();
                let rows: Vec<VersionRow> = snapshot
                    .data
                    .as_deref()
                    .map(|versions| {
                        versions
                            .iter()
                            .map(|version| words::version(version, locale))
                            .collect()
                    })
                    .unwrap_or_default();
                if snapshot.data.is_some() {
                    panel.inner.state.borrow_mut().versions = snapshot.data;
                }
                panel.with(|notes| {
                    notes.set_versions(model(rows));
                    notes.set_versions_loading(loading);
                    notes.set_versions_failed(failed);
                });
                true
            },
        );
        self.inner
            .state
            .borrow_mut()
            .following_versions
            .extend(listing);
    }

    fn choose_version(&self, index: i32) {
        let (page, version) = {
            let state = self.inner.state.borrow();
            let version = usize::try_from(index).ok().and_then(|index| {
                state
                    .versions
                    .as_deref()
                    .and_then(|versions| versions.get(index))
                    .map(|version| version.version)
            });
            (state.open.id, version)
        };
        let (Some(page), Some(version)) = (page, version) else {
            return;
        };
        {
            let mut state = self.inner.state.borrow_mut();
            state.version = Some(version);
            // The list keeps being followed; the text before is not needed any more.
            state.following_versions.truncate(1);
        }
        self.with(|notes| {
            notes.set_version_chosen(index);
            notes.set_version_loading(true);
            notes.set_restore_failed(false);
        });
        let weak = Rc::downgrade(&self.inner);
        let reading = follow(
            &self.inner.around.store,
            &notes::version(page, version),
            move |snapshot: Snapshot<PageVersionContent>| {
                let Some(inner) = weak.upgrade() else {
                    return false;
                };
                let panel = Self { inner };
                if panel.inner.state.borrow().version != Some(version) {
                    return false;
                }
                let failed = matches!(snapshot.status, Status::Failed(_));
                let text: SharedString = match snapshot.data.as_deref() {
                    Some(content) => content.plain_text.as_str().into(),
                    None if failed => panel.text(key!("notebooks.loadFailed")).into(),
                    None => SharedString::new(),
                };
                let loading = snapshot.data.is_none() && !failed;
                panel.with(|notes| {
                    notes.set_version_text(text);
                    notes.set_version_loading(loading);
                });
                true
            },
        );
        self.inner
            .state
            .borrow_mut()
            .following_versions
            .extend(reading);
    }

    fn restore(&self) {
        let (Some(page), Some(version)) = ({
            let state = self.inner.state.borrow();
            (state.open.id, state.version)
        }) else {
            return;
        };
        self.with(|notes| {
            notes.set_restoring(true);
            notes.set_restore_failed(false);
        });
        // The editor gets the restored text through the page's channel, like anyone's edit.
        let mutation = Mutation::new(Change::post(format!(
            "/pages/{page}/versions/{version}/restore"
        )))
        .affects(Topic::item(page, "page"));
        self.send(mutation, |panel, answer: Result<PageVersion, ApiError>| {
            match answer {
                Ok(_) => {
                    panel.with(|notes| {
                        notes.set_restoring(false);
                        notes.set_listing_versions(false);
                    });
                    let done = panel.text(key!("notebooks.versions.restored"));
                    panel.inner.around.toasts.show(Toast::done(done));
                }
                Err(error) => {
                    tracing::warn!(area = "notes", code = ?error.failure, "a version was not restored");
                    panel.with(|notes| {
                        notes.set_restoring(false);
                        notes.set_restore_failed(true);
                    });
                }
            }
        });
    }

    /// The sharing window changes members and links without the store: what it may have changed
    /// is asked for again.
    fn shared(&self) {
        let (open, current) = {
            let state = self.inner.state.borrow();
            (state.open.id, state.current)
        };
        let mut topics = vec![Topic::kind("notebook")];
        topics.extend(open.map(Topic::Item));
        topics.extend(current.map(Topic::Item));
        self.inner.around.store.invalidate(&topics);
    }

    fn retry(&self) {
        let (failed, open) = {
            let state = self.inner.state.borrow();
            (state.failed, state.open.id)
        };
        if failed {
            self.follow_notebooks();
        } else if let Some(open) = open {
            self.open_page(open, false);
        }
    }

    /// Sends `mutation`; `then` runs with the answer if the panel is still there.
    fn send<R: client_core::state::Data + Send>(
        &self,
        mutation: Mutation,
        then: impl FnOnce(&Self, Result<R, ApiError>) + 'static,
    ) {
        let store = self.inner.around.store.clone();
        let weak = Rc::downgrade(&self.inner);
        let sent = slint::spawn_local(async move {
            // Each press is its own change; the buttons are busy until the answer.
            let mut submission = Submission::default();
            let answer = store.submit(&mut submission, mutation).await;
            if let Some(inner) = weak.upgrade() {
                then(&Self { inner }, answer);
            }
        });
        if let Err(error) = sent {
            tracing::error!(%error, "a notebook change could not wait for its answer");
        }
    }
}
