//! The filter over everything the user can see, and saved views (`F1`–`F3`).

use std::cell::RefCell;
use std::rc::Rc;

use client_core::api::{ApiError, Change, Nothing, Submission};
use client_core::collections::{
    self, DATE_FIELDS, KINDS, LAST_DAYS, NameWrong, STATES, STATUSES, STEP, clean, date_field_text,
    is_empty, kind_name, same, state_text, status_text, to_name, toggled, with_last_days,
};
use client_core::contracts::error::ErrorCode;
use client_core::contracts::items::{
    CreateSavedViewRequest, DateField, Item, ItemFilter, ListState, SavedView, Tag,
    UpdateSavedViewRequest,
};
use client_core::contracts::page::Page;
use client_core::contracts::social::Friend;
use client_core::contracts::teams::Team;
use client_core::i18n::Language;
use client_core::key;
use client_core::social;
use client_core::state::{Data, Mutation, Query, Status, Topic};
use client_core::{tags, teams};
use client_ui::collections::{FilterRow, ItemLine, PickChip, ViewsPage};
use slint::{ComponentHandle, Global, SharedString, Weak};
use uuid::Uuid;

use crate::{Followed, Surroundings, follow, rows, spawn};

/// Told the pinned views, by id and name, and the open one.
type Told = Box<dyn Fn(&[(Uuid, String)], Option<Uuid>)>;

/// Fills `ViewsPage` and answers it. Clones share the same state.
pub struct ViewsPanel<W: ComponentHandle + 'static> {
    inner: Rc<Inner<W>>,
}

impl<W: ComponentHandle + 'static> Clone for ViewsPanel<W> {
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
    /// Told the pinned views and the open one, for the sidebar (`F2`).
    pinned: RefCell<Option<Told>>,
}

#[derive(Default)]
struct State {
    signed_in: bool,
    /// The screen was opened: the filter's choices and results are read.
    opened: bool,
    views: Followed<Vec<SavedView>>,
    tags: Followed<Vec<Tag>>,
    teams: Followed<Vec<Team>>,
    friends: Followed<Vec<Friend>>,
    results: Followed<Page<Item>>,
    /// What the results were read for: the filter and how many.
    reading: Option<(ItemFilter, usize)>,
    /// The open view, and the filter as changed since.
    chosen: Option<Uuid>,
    draft: Option<ItemFilter>,
    count: usize,
    naming: bool,
    name_wrong: Option<NameWrong>,
    busy: bool,
    problem: bool,
    confirming: bool,
    submission: Submission,
}

impl State {
    fn chosen_view(&self) -> Option<&SavedView> {
        let id = self.chosen?;
        collections::view(self.views.data.as_deref()?, id)
    }

    /// What the screen shows: the changed filter, else the open view's, else everything.
    fn filter(&self) -> ItemFilter {
        self.draft
            .clone()
            .or_else(|| self.chosen_view().map(|view| view.filter.clone()))
            .unwrap_or_default()
    }
}

impl<W> ViewsPanel<W>
where
    W: ComponentHandle + 'static,
    for<'a> ViewsPage<'a>: Global<'a, W>,
{
    /// Connects `ViewsPage` in `window`.
    pub fn attach(window: &W, around: Surroundings) -> Self {
        let panel = Self {
            inner: Rc::new(Inner {
                window: window.as_weak(),
                around,
                state: RefCell::default(),
                pinned: RefCell::default(),
            }),
        };
        let weak = Rc::downgrade(&panel.inner);
        let with = move |run: &dyn Fn(Self)| {
            if let Some(inner) = weak.upgrade() {
                run(Self { inner });
            }
        };
        let model = window.global::<ViewsPage<'_>>();
        let on = with.clone();
        model.on_choose(move |id| on(&|panel| panel.choose(&id, true)));
        let on = with.clone();
        model.on_toggled(move |row, id| on(&|panel| panel.toggle(&row, &id)));
        let on = with.clone();
        model.on_open(move |id| {
            on(&|panel| {
                if let Ok(id) = Uuid::parse_str(&id) {
                    (panel.inner.around.opened)(id);
                }
            });
        });
        let on = with.clone();
        model.on_load_more(move || {
            on(&|panel| {
                panel.inner.state.borrow_mut().count += STEP;
                panel.read_results();
            });
        });
        let on = with.clone();
        model.on_retry(move || {
            on(&|panel| {
                panel
                    .inner
                    .around
                    .store
                    .invalidate(&[Topic::Items, Topic::Views]);
            });
        });
        let on = with.clone();
        model.on_start_saving(move || {
            on(&|panel| {
                {
                    let mut state = panel.inner.state.borrow_mut();
                    state.naming = true;
                    state.name_wrong = None;
                    state.problem = false;
                }
                if let Some(window) = panel.inner.window.upgrade() {
                    let model = window.global::<ViewsPage<'_>>();
                    model.set_name("".into());
                    model.set_pin_new(true);
                }
                panel.show();
            });
        });
        let on = with.clone();
        model.on_save(move || on(&|panel| panel.save()));
        let on = with.clone();
        model.on_cancel_saving(move || {
            on(&|panel| {
                panel.inner.state.borrow_mut().naming = false;
                panel.show();
            });
        });
        let on = with.clone();
        model.on_toggle_pin(move || {
            on(&|panel| {
                let pinned = panel
                    .inner
                    .state
                    .borrow()
                    .chosen_view()
                    .map(|view| view.pinned);
                if let Some(pinned) = pinned {
                    panel.change(UpdateSavedViewRequest {
                        pinned: Some(!pinned),
                        ..UpdateSavedViewRequest::default()
                    });
                }
            });
        });
        let on = with.clone();
        model.on_save_changes(move || {
            on(&|panel| {
                let filter = clean(&panel.inner.state.borrow().filter());
                panel.change(UpdateSavedViewRequest {
                    filter: Some(filter),
                    ..UpdateSavedViewRequest::default()
                });
            });
        });
        model.on_delete(move || with(&|panel| panel.delete()));
        panel
    }

    /// Calls `told` with the pinned views and the open one whenever they may have changed.
    pub fn when_pinned(&self, told: impl Fn(&[(Uuid, String)], Option<Uuid>) + 'static) {
        *self.inner.pinned.borrow_mut() = Some(Box::new(told));
        self.show();
    }

    /// Opens a view from the sidebar; it never closes it.
    pub fn choose_pinned(&self, id: Uuid) {
        self.choose(&id.to_string(), false);
    }

    /// Starts with a user signed in: the views are read for the sidebar.
    pub fn follow(&self) {
        self.forget();
        self.inner.state.borrow_mut().signed_in = true;
        let handle = self.watch(collections::views(), |state| &mut state.views);
        self.inner.state.borrow_mut().views.handle = handle;
        self.show();
    }

    /// The screen is in sight: its choices and results are read once.
    pub fn open(&self) {
        {
            let mut state = self.inner.state.borrow_mut();
            if !state.signed_in || state.opened {
                drop(state);
                self.show();
                return;
            }
            state.opened = true;
            if state.count == 0 {
                state.count = STEP;
            }
        }
        let tags = self.watch(tags::tags(), |state| &mut state.tags);
        let teams = self.watch(teams::teams(), |state| &mut state.teams);
        let friends = self.watch(social::friends(), |state| &mut state.friends);
        {
            let mut state = self.inner.state.borrow_mut();
            state.tags.handle = tags;
            state.teams.handle = teams;
            state.friends.handle = friends;
        }
        self.read_results();
    }

    fn watch<T: Data>(
        &self,
        query: Query<T>,
        place: fn(&mut State) -> &mut Followed<T>,
    ) -> Option<slint::JoinHandle<()>> {
        follow(
            &self.inner.around.store,
            &query,
            Rc::downgrade(&self.inner),
            move |inner, status, data| {
                {
                    let mut state = inner.state.borrow_mut();
                    let list = place(&mut state);
                    list.status = Some(status);
                    if data.is_some() {
                        list.data = data;
                    }
                }
                let panel = Self {
                    inner: Rc::clone(inner),
                };
                // The open view's filter may have arrived only now.
                panel.read_results();
            },
        )
    }

    /// Reads the results for the filter shown, when it is not what was read.
    fn read_results(&self) {
        let wanted = {
            let state = self.inner.state.borrow();
            if !state.opened {
                drop(state);
                self.show();
                return;
            }
            // A view opened from the sidebar waits for the views, so the unfiltered list does
            // not flash.
            if state.chosen.is_some() && state.views.data.is_none() {
                drop(state);
                self.show();
                return;
            }
            (clean(&state.filter()), state.count)
        };
        if self.inner.state.borrow().reading.as_ref() == Some(&wanted) {
            self.show();
            return;
        }
        {
            let mut state = self.inner.state.borrow_mut();
            // Reading more of the same keeps what is shown until the rest arrives.
            let more = state
                .reading
                .as_ref()
                .is_some_and(|(filter, _)| *filter == wanted.0);
            if let Some(handle) = state.results.handle.take() {
                handle.abort();
            }
            if !more {
                state.results.data = None;
            }
            state.results.status = None;
            state.reading = Some(wanted.clone());
        }
        let handle = follow(
            &self.inner.around.store,
            &collections::filtered(&wanted.0, wanted.1),
            Rc::downgrade(&self.inner),
            |inner, status, data| {
                {
                    let mut state = inner.state.borrow_mut();
                    state.results.status = Some(status);
                    if data.is_some() {
                        state.results.data = data;
                    }
                }
                Self {
                    inner: Rc::clone(inner),
                }
                .show();
            },
        );
        self.inner.state.borrow_mut().results.handle = handle;
        self.show();
    }

    fn forget(&self) {
        {
            let mut state = self.inner.state.borrow_mut();
            state.views.stop();
            state.tags.stop();
            state.teams.stop();
            state.friends.stop();
            state.results.stop();
            *state = State::default();
        }
        self.show();
    }

    /// Opens a view; from the chips, the open one closes again.
    fn choose(&self, id: &str, closes: bool) {
        let Ok(id) = Uuid::parse_str(id) else {
            return;
        };
        {
            let mut state = self.inner.state.borrow_mut();
            state.chosen = if closes && state.chosen == Some(id) {
                None
            } else {
                Some(id)
            };
            state.draft = None;
            state.count = STEP;
            state.naming = false;
            state.confirming = false;
            state.problem = false;
        }
        self.read_results();
    }

    fn toggle(&self, row: &str, id: &str) {
        {
            let mut state = self.inner.state.borrow_mut();
            let mut filter = state.filter();
            let ids = || Uuid::parse_str(id).ok();
            match row {
                "state" => {
                    filter.state = STATES
                        .into_iter()
                        .find(|state| state_word(*state) == id)
                        .filter(|state| *state != ListState::Active);
                }
                "kind" => filter.kinds = toggled(filter.kinds.as_deref(), &id.to_owned()),
                "status" => filter.statuses = toggled(filter.statuses.as_deref(), &id.to_owned()),
                "date" => {
                    if let Ok(days) = id.parse() {
                        filter.date = with_last_days(filter.date, days);
                    }
                }
                "field" => {
                    if let (Some(date), Some(field)) = (
                        filter.date.as_mut(),
                        DATE_FIELDS
                            .into_iter()
                            .find(|field| field_word(*field) == id),
                    ) {
                        date.field = field;
                    }
                }
                "tag" => {
                    if let Some(id) = ids() {
                        filter.tag_ids = toggled(filter.tag_ids.as_deref(), &id);
                    }
                }
                "team" => {
                    if let Some(id) = ids() {
                        filter.team_ids = toggled(filter.team_ids.as_deref(), &id);
                    }
                }
                "person" => {
                    if let Some(id) = ids() {
                        filter.people = toggled(filter.people.as_deref(), &id);
                    }
                }
                _ => return,
            }
            state.draft = Some(filter);
            state.count = STEP;
            state.confirming = false;
        }
        self.read_results();
    }

    /// Keeps the filter as a new view and opens it (`F2`).
    fn save(&self) {
        let (typed, pinned) = self
            .inner
            .window
            .upgrade()
            .map(|window| {
                let model = window.global::<ViewsPage<'_>>();
                (model.get_name().to_string(), model.get_pin_new())
            })
            .unwrap_or_default();
        let (request, mut submission) = {
            let mut state = self.inner.state.borrow_mut();
            if state.busy {
                return;
            }
            let others = state.views.data.as_deref().map_or(&[][..], Vec::as_slice);
            let name = match to_name(&typed, others) {
                Ok(name) => name,
                Err(wrong) => {
                    state.name_wrong = Some(wrong);
                    drop(state);
                    self.show();
                    return;
                }
            };
            state.name_wrong = None;
            state.busy = true;
            state.problem = false;
            let request = CreateSavedViewRequest {
                name,
                filter: clean(&state.filter()),
                pinned: Some(pinned),
                position: None,
            };
            (request, std::mem::take(&mut state.submission))
        };
        self.show();
        let mutation =
            Mutation::new(Change::post("/saved-views").json(&request)).affects([Topic::Views]);
        let store = self.inner.around.store.clone();
        let weak = Rc::downgrade(&self.inner);
        spawn(async move {
            let answer: Result<SavedView, ApiError> = store.submit(&mut submission, mutation).await;
            let Some(inner) = weak.upgrade() else {
                return;
            };
            {
                let mut state = inner.state.borrow_mut();
                state.busy = false;
                match answer {
                    Ok(view) => {
                        state.naming = false;
                        state.chosen = Some(view.id);
                        state.draft = None;
                    }
                    Err(error) if error.code() == Some(ErrorCode::Conflict) => {
                        state.name_wrong = Some(NameWrong::Taken);
                    }
                    Err(error) => {
                        tracing::warn!(area = "views", code = ?error.failure, "a view was not saved");
                        state.problem = true;
                        state.submission = submission;
                    }
                }
            }
            Self { inner }.read_results();
        });
    }

    /// Changes the open view.
    fn change(&self, request: UpdateSavedViewRequest) {
        let (id, mut submission) = {
            let mut state = self.inner.state.borrow_mut();
            let Some(id) = state.chosen else {
                return;
            };
            if state.busy {
                return;
            }
            state.busy = true;
            state.problem = false;
            state.confirming = false;
            (id, Submission::default())
        };
        self.show();
        let saves_filter = request.filter.is_some();
        let mutation = Mutation::new(Change::patch(format!("/saved-views/{id}")).json(&request))
            .affects([Topic::Views]);
        let store = self.inner.around.store.clone();
        let weak = Rc::downgrade(&self.inner);
        spawn(async move {
            let answer: Result<SavedView, ApiError> = store.submit(&mut submission, mutation).await;
            let Some(inner) = weak.upgrade() else {
                return;
            };
            {
                let mut state = inner.state.borrow_mut();
                state.busy = false;
                match answer {
                    Ok(_) if saves_filter => state.draft = None,
                    Ok(_) => {}
                    Err(error) => {
                        tracing::warn!(area = "views", code = ?error.failure, "a view was not changed");
                        state.problem = true;
                    }
                }
            }
            Self { inner }.read_results();
        });
    }

    /// The first press asks; the second deletes the open view.
    fn delete(&self) {
        let id = {
            let mut state = self.inner.state.borrow_mut();
            let Some(id) = state.chosen else {
                return;
            };
            if state.busy {
                return;
            }
            if !state.confirming {
                state.confirming = true;
                drop(state);
                self.show();
                return;
            }
            state.confirming = false;
            state.busy = true;
            state.problem = false;
            id
        };
        self.show();
        let mutation =
            Mutation::new(Change::delete(format!("/saved-views/{id}"))).affects([Topic::Views]);
        let store = self.inner.around.store.clone();
        let weak = Rc::downgrade(&self.inner);
        spawn(async move {
            let mut submission = Submission::default();
            let answer: Result<Nothing, ApiError> = store.submit(&mut submission, mutation).await;
            let Some(inner) = weak.upgrade() else {
                return;
            };
            {
                let mut state = inner.state.borrow_mut();
                state.busy = false;
                match answer {
                    Ok(_) => {
                        state.chosen = None;
                        state.draft = None;
                    }
                    Err(error) => {
                        tracing::warn!(area = "views", code = ?error.failure, "a view was not deleted");
                        state.problem = true;
                    }
                }
            }
            Self { inner }.read_results();
        });
    }

    fn show(&self) {
        let Some(window) = self.inner.window.upgrade() else {
            return;
        };
        let model = window.global::<ViewsPage<'_>>();
        let language = self.inner.around.localization.current().language;
        let state = self.inner.state.borrow();
        let views = state.views.data.as_deref().map_or(&[][..], Vec::as_slice);
        let chosen = state.chosen_view();
        let chip = |view: &SavedView| PickChip {
            id: view.id.to_string().into(),
            text: view.name.as_str().into(),
            on: chosen.is_some_and(|chosen| chosen.id == view.id),
        };
        model.set_views(rows(views.iter().map(chip)));
        if let Some(told) = self.inner.pinned.borrow().as_ref() {
            let pinned: Vec<(Uuid, String)> = views
                .iter()
                .filter(|view| view.pinned)
                .map(|view| (view.id, view.name.clone()))
                .collect();
            told(&pinned, chosen.map(|view| view.id));
        }
        model.set_chosen(chosen.map_or_else(SharedString::new, |view| view.id.to_string().into()));
        model.set_chosen_pinned(chosen.is_some_and(|view| view.pinned));
        let filter = state.filter();
        model.set_dirty(chosen.is_some_and(|view| !same(&view.filter, &filter)));
        model.set_can_save(!is_empty(&filter));
        model.set_rows(rows(filter_rows(&state, &filter, language).into_iter()));

        let page = state.results.data.as_deref();
        model.set_loading(state.opened && page.is_none() && !state.results.failed());
        model.set_failed(state.results.failed());
        model.set_results(rows(page.iter().flat_map(|page| page.items.iter()).map(
            |item| ItemLine {
                id: item.id.to_string().into(),
                kind: kind_name(&item.kind, language).into(),
                title: item.title.as_str().into(),
                note: "".into(),
                busy: false,
                problem: "".into(),
            },
        )));
        let shown = page.map_or(0, |page| page.items.len());
        let asked = state.reading.as_ref().map_or(0, |(_, count)| *count);
        model.set_more(
            page.is_some_and(|page| page.next_cursor.is_some())
                && shown < collections::MOST
                && asked < collections::MOST,
        );
        let waiting = matches!(
            state.results.status,
            None | Some(Status::Loading | Status::Refreshing)
        );
        model.set_loading_more(page.is_some() && shown < asked && waiting);

        model.set_naming(state.naming);
        model.set_name_error(state.name_wrong.map_or_else(SharedString::new, |wrong| {
            language.text(wrong.text()).into()
        }));
        model.set_busy(state.busy);
        model.set_problem(state.problem);
        model.set_confirming(state.confirming);
    }
}

fn state_word(state: ListState) -> &'static str {
    match state {
        ListState::Active => "active",
        ListState::Archived => "archived",
        ListState::Trash => "trash",
    }
}

fn field_word(field: DateField) -> &'static str {
    match field {
        DateField::Updated => "updated",
        DateField::Created => "created",
        DateField::LastTouched => "last_touched",
    }
}

/// The filter's rows; a row with nothing to choose is left out.
fn filter_rows(state: &State, filter: &ItemFilter, language: Language) -> Vec<FilterRow> {
    let row = |key: &str, label, choices: Vec<PickChip>| FilterRow {
        key: key.into(),
        label: language.text(label).into(),
        choices: rows(choices.into_iter()),
    };
    let chip = |id: String, text: &str, on: bool| PickChip {
        id: id.into(),
        text: text.into(),
        on,
    };
    let has = |list: &Option<Vec<String>>, value: &str| {
        list.as_ref()
            .is_some_and(|list| list.iter().any(|it| it == value))
    };
    let has_id = |list: &Option<Vec<Uuid>>, value: Uuid| {
        list.as_ref().is_some_and(|list| list.contains(&value))
    };
    let current = filter.state.unwrap_or_default();
    let mut all = vec![
        row(
            "state",
            key!("views.filter.state"),
            STATES
                .into_iter()
                .map(|it| {
                    chip(
                        state_word(it).into(),
                        language.text(state_text(it)),
                        it == current,
                    )
                })
                .collect(),
        ),
        row(
            "kind",
            key!("views.filter.kind"),
            KINDS
                .into_iter()
                .map(|kind| {
                    chip(
                        kind.into(),
                        kind_name(kind, language),
                        has(&filter.kinds, kind),
                    )
                })
                .collect(),
        ),
        row(
            "status",
            key!("views.filter.status"),
            STATUSES
                .into_iter()
                .map(|status| {
                    chip(
                        status.into(),
                        language.text(status_text(status)),
                        has(&filter.statuses, status),
                    )
                })
                .collect(),
        ),
        row(
            "date",
            key!("views.filter.date"),
            LAST_DAYS
                .into_iter()
                .map(|days| {
                    chip(
                        days.to_string(),
                        &language.count(key!("views.lastDays"), days.into(), &[]),
                        filter.date.and_then(|date| date.last_days) == Some(days),
                    )
                })
                .collect(),
        ),
    ];
    if let Some(date) = filter.date {
        all.push(row(
            "field",
            key!("views.filter.dateField"),
            DATE_FIELDS
                .into_iter()
                .map(|field| {
                    chip(
                        field_word(field).into(),
                        language.text(date_field_text(field)),
                        date.field == field,
                    )
                })
                .collect(),
        ));
    }
    let tags = state.tags.data.as_deref().map_or(&[][..], Vec::as_slice);
    if !tags.is_empty() {
        all.push(row(
            "tag",
            key!("views.filter.tag"),
            tags.iter()
                .map(|tag| {
                    chip(
                        tag.id.to_string(),
                        &tag.name,
                        has_id(&filter.tag_ids, tag.id),
                    )
                })
                .collect(),
        ));
    }
    let teams = state.teams.data.as_deref().map_or(&[][..], Vec::as_slice);
    if !teams.is_empty() {
        all.push(row(
            "team",
            key!("views.filter.team"),
            teams
                .iter()
                .map(|team| {
                    chip(
                        team.id.to_string(),
                        &team.name,
                        has_id(&filter.team_ids, team.id),
                    )
                })
                .collect(),
        ));
    }
    // `F3`: only friends can be chosen.
    let friends = state.friends.data.as_deref().map_or(&[][..], Vec::as_slice);
    if !friends.is_empty() {
        all.push(row(
            "person",
            key!("views.filter.person"),
            friends
                .iter()
                .map(|friend| {
                    chip(
                        friend.user_id.to_string(),
                        &friend.display_name,
                        has_id(&filter.people, friend.user_id),
                    )
                })
                .collect(),
        ));
    }
    all
}
