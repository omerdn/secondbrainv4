//! The lifestyle modules (T8.7.6, PRD `M1`, `M3`, `AK5`, ADR-0025): series and films, books and
//! courses, a daily calorie limit and belongings. The screens are `ui/slint/features/lifestyle`.
//!
//! - Each screen shows only while its module is on; while it is off nothing of it is read (`M1`).
//! - Series and books share one screen: the user's furthest part, one press for the next one, and
//!   the progress of friends who share the item side by side (`AK5`).
//! - A meal is an entry of the calorie tracker with its name as the note; a belonging's place is its
//!   item's description.
//!
//! Everything here runs on the interface thread; the [`Store`] does the waiting.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use chrono::NaiveDate;
use client_core::api::{ApiError, Change, Nothing, Submission};
use client_core::contracts::items::{Item, ItemMembers, ModuleState, UpdateItemRequest};
use client_core::contracts::lifestyle::{
    Belonging, Book, BookKind, CalorieLimit, CreateBelongingRequest, CreateBookRequest,
    CreateCalorieLimitRequest, CreateShowRequest, Show, ShowKind,
};
use client_core::contracts::page::Page;
use client_core::contracts::tracking::{
    CreateEntryRequest, EntryView, TrackerSummary, TrackerView,
};
use client_core::i18n::{Key, Language, Localization};
use client_core::key;
use client_core::lifestyle::{self, PlaceWrong, Wrong};
use client_core::modules;
use client_core::state::{Data, Mutation, Query, Status, Store, Topic};
use client_ui::lifestyle::{
    AlongLine, CalorieLine, LifestylePage, MealLine, PlaceGroup, ProgressLine, TabItem, ThingLine,
};
use rust_decimal::Decimal;
use rust_decimal::prelude::ToPrimitive;
use slint::{ComponentHandle, Global, JoinHandle, ModelRc, SharedString, VecModel, Weak};
use uuid::Uuid;

/// One of the modules here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Module {
    Series,
    Books,
    Calories,
    Belongings,
}

impl Module {
    /// Its key on the server, also its texts' namespace.
    fn key(self) -> &'static str {
        match self {
            Self::Series => "series",
            Self::Books => "books",
            Self::Calories => "calories",
            Self::Belongings => "belongings",
        }
    }

    /// The kinds of its objects.
    fn kinds(self) -> &'static [&'static str] {
        match self {
            Self::Series => &[lifestyle::SERIES_KIND, lifestyle::FILM_KIND],
            Self::Books => &[lifestyle::BOOK_KIND, lifestyle::COURSE_KIND],
            Self::Calories => &[lifestyle::CALORIES_KIND],
            Self::Belongings => &[lifestyle::BELONGING_KIND],
        }
    }

    fn topics(self) -> Vec<Topic> {
        self.kinds().iter().map(|kind| Topic::kind(kind)).collect()
    }
}

/// What the screens need from the app.
pub struct Surroundings {
    pub store: Store,
    pub localization: Localization,
    /// Opens an item's history and details: series, books and calories are trackers (ADR-0025).
    pub details: Rc<dyn Fn(Uuid)>,
    /// Opens the settings, where a module is turned on.
    pub settings: Rc<dyn Fn()>,
}

/// Fills `LifestylePage` and answers it. Clones share the same state.
pub struct LifestylePanel<W: ComponentHandle + 'static> {
    inner: Rc<Inner<W>>,
}

impl<W: ComponentHandle + 'static> Clone for LifestylePanel<W> {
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

/// A module's list as the server gave it.
struct Read<T> {
    data: Option<Arc<Vec<T>>>,
    status: Option<Status>,
}

impl<T> Default for Read<T> {
    fn default() -> Self {
        Self {
            data: None,
            status: None,
        }
    }
}

impl<T> Read<T> {
    fn arrived(&mut self, status: Status, data: Option<Arc<Vec<T>>>) {
        self.status = Some(status);
        if data.is_some() {
            self.data = data;
        }
    }

    fn failed(&self) -> bool {
        self.data.is_none() && matches!(self.status, Some(Status::Failed(_)))
    }
}

/// Something read for one item, and the reading.
type Followed<T> = (Option<Arc<T>>, Option<JoinHandle<()>>);

#[derive(Default)]
struct State {
    me: Option<Uuid>,
    modules: Option<Arc<Vec<ModuleState>>>,
    following: Vec<JoinHandle<()>>,
    /// The progress screen shows this module's items.
    progress: Option<Module>,
    /// The lists being read, by module: each from its screen's first opening while it is on.
    reading: HashMap<Module, Vec<JoinHandle<()>>>,
    series: Read<Show>,
    books: Read<Book>,
    calories: Read<CalorieLimit>,
    belongings: Read<Belonging>,
    /// Who shares an item, for the names next to their progress.
    members: HashMap<Uuid, Followed<ItemMembers>>,
    /// Today's meals under a calorie limit, by limit and day.
    meals: HashMap<(Uuid, NaiveDate), Followed<Page<EntryView>>>,
    /// Per item: a part, a meal or a move on its way.
    items: HashMap<Uuid, Entry>,
    progress_form: Form<Wrong>,
    limit_form: Form<LimitWrong>,
    thing_form: Form<ThingWrong>,
    /// What the belongings are filtered by.
    query: String,
}

#[derive(Default)]
struct Entry {
    busy: bool,
    wrong: bool,
    failed: bool,
    cleared: i32,
    /// A belonging being moved; what is wrong with its new place.
    moving: bool,
    place_wrong: Option<PlaceWrong>,
    with: Submission,
}

/// A form for something new.
struct Form<E> {
    wrong: Option<E>,
    busy: bool,
    failed: bool,
    created: i32,
    with: Submission,
}

impl<E> Default for Form<E> {
    fn default() -> Self {
        Self {
            wrong: None,
            busy: false,
            failed: false,
            created: 0,
            with: Submission::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LimitWrong {
    Name,
    Limit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ThingWrong {
    Name,
    Place(PlaceWrong),
}

impl<W> LifestylePanel<W>
where
    W: ComponentHandle + 'static,
    for<'a> LifestylePage<'a>: Global<'a, W>,
{
    /// Connects `LifestylePage` in `window`. Nothing is read until [`follow`](Self::follow).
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
        let model = window.global::<LifestylePage<'_>>();
        let on = with.clone();
        model.on_retry(move || on(&|panel| panel.retry()));
        let on = with.clone();
        model.on_open_settings(move || on(&|panel| (panel.inner.around.settings)()));
        let on = with.clone();
        model.on_details(move |id| {
            on(&|panel| {
                if let Ok(id) = Uuid::parse_str(&id) {
                    (panel.inner.around.details)(id);
                }
            });
        });
        let on = with.clone();
        model.on_record(move |id, part| on(&|panel| panel.record(&id, &part)));
        let on = with.clone();
        model.on_mark(move |id, part| {
            on(&|panel| {
                if let Ok(part) = u32::try_from(part) {
                    panel.save_part(&id, part);
                }
            });
        });
        let on = with.clone();
        model.on_create_progress(move |name, total| {
            on(&|panel| panel.create_progress(&name, &total));
        });
        let on = with.clone();
        model.on_add_meal(move |id, meal, kcal| on(&|panel| panel.add_meal(&id, &meal, &kcal)));
        let on = with.clone();
        model.on_create_limit(move |name, limit| on(&|panel| panel.create_limit(&name, &limit)));
        let on = with.clone();
        model.on_find(move |query| {
            on(&|panel| {
                panel.inner.state.borrow_mut().query = query.to_string();
                panel.show();
            });
        });
        let on = with.clone();
        model.on_toggle_move(move |id| on(&|panel| panel.toggle_move(&id)));
        let on = with.clone();
        model.on_move(move |id, place| on(&|panel| panel.move_thing(&id, &place)));
        model.on_create_thing(move |name, place| {
            with(&|panel| panel.create_thing(&name, &place));
        });
        panel
    }

    /// Starts with `me` signed in: which modules are on is followed from now on.
    pub fn follow(&self, me: Uuid) {
        self.stop();
        *self.inner.state.borrow_mut() = State {
            me: Some(me),
            ..State::default()
        };
        let watched = self.watch(
            modules::modules(),
            Box::new(|panel, _, data| {
                if data.is_some() {
                    panel.inner.state.borrow_mut().modules = data;
                    panel.read_all();
                }
            }),
        );
        self.inner.state.borrow_mut().following.extend(watched);
        self.show();
    }

    /// `module`'s screen is in sight: its list is read, if it is on.
    pub fn open(&self, module: Module) {
        {
            let mut state = self.inner.state.borrow_mut();
            state.reading.entry(module).or_default();
            if matches!(module, Module::Series | Module::Books) && state.progress != Some(module) {
                state.progress = Some(module);
                state.progress_form = Form::default();
                drop(state);
                if let Some(window) = self.inner.window.upgrade() {
                    window.global::<LifestylePage<'_>>().set_progress_kind(0);
                }
            }
        }
        self.read(module);
        self.show();
    }

    /// Whether `module` is on for the user; `None` until the server has said.
    fn on(&self, module: Module) -> Option<bool> {
        let state = self.inner.state.borrow();
        modules::is_on(state.modules.as_deref().map(Vec::as_slice), module.key())
    }

    fn read_all(&self) {
        let opened: Vec<Module> = self.inner.state.borrow().reading.keys().copied().collect();
        for module in opened {
            self.read(module);
        }
    }

    /// Reads `module`'s list once its screen was opened and while it is on; lets it go once off.
    fn read(&self, module: Module) {
        let on = self.on(module) == Some(true);
        let start = {
            let mut state = self.inner.state.borrow_mut();
            let Some(reading) = state.reading.get_mut(&module) else {
                return;
            };
            if !on {
                for handle in reading.drain(..) {
                    handle.abort();
                }
                match module {
                    Module::Series => state.series = Read::default(),
                    Module::Books => state.books = Read::default(),
                    Module::Calories => state.calories = Read::default(),
                    Module::Belongings => state.belongings = Read::default(),
                }
            }
            on && state.me.is_some() && state.reading.get(&module).is_some_and(Vec::is_empty)
        };
        if !start {
            return;
        }
        let watched = match module {
            Module::Series => self.watch(
                lifestyle::series(),
                Box::new(|panel, status, data| {
                    panel.inner.state.borrow_mut().series.arrived(status, data);
                    panel.follow_members();
                }),
            ),
            Module::Books => self.watch(
                lifestyle::books(),
                Box::new(|panel, status, data| {
                    panel.inner.state.borrow_mut().books.arrived(status, data);
                    panel.follow_members();
                }),
            ),
            Module::Calories => self.watch(
                lifestyle::calories(),
                Box::new(|panel, status, data| {
                    panel
                        .inner
                        .state
                        .borrow_mut()
                        .calories
                        .arrived(status, data);
                    panel.follow_meals();
                }),
            ),
            Module::Belongings => self.watch(
                lifestyle::belongings(),
                Box::new(|panel, status, data| {
                    panel
                        .inner
                        .state
                        .borrow_mut()
                        .belongings
                        .arrived(status, data);
                }),
            ),
        };
        self.inner
            .state
            .borrow_mut()
            .reading
            .entry(module)
            .or_default()
            .extend(watched);
    }

    /// Reads who shares each item with more than one person's progress (`AK5`).
    fn follow_members(&self) {
        let shared: Vec<Uuid> = {
            let state = self.inner.state.borrow();
            let shows = state.series.data.iter().flat_map(|list| list.iter());
            let books = state.books.data.iter().flat_map(|list| list.iter());
            shows
                .map(|show| (&show.tracker, &show.progress))
                .chain(books.map(|book| (&book.tracker, &book.progress)))
                .filter(|(_, progress)| progress.people.len() > 1)
                .map(|(tracker, _)| tracker.item.id)
                .filter(|id| !state.members.contains_key(id))
                .collect()
        };
        for id in shared {
            self.inner
                .state
                .borrow_mut()
                .members
                .insert(id, (None, None));
            let handle = self.watch(
                lifestyle::members(id),
                Box::new(move |panel, _, data| {
                    if let Some(entry) = panel.inner.state.borrow_mut().members.get_mut(&id)
                        && data.is_some()
                    {
                        entry.0 = data;
                    }
                }),
            );
            if let Some(entry) = self.inner.state.borrow_mut().members.get_mut(&id) {
                entry.1 = handle;
            }
        }
    }

    /// Reads today's meals under each calorie limit.
    fn follow_meals(&self) {
        let days: Vec<(Uuid, NaiveDate)> = {
            let state = self.inner.state.borrow();
            state
                .calories
                .data
                .iter()
                .flat_map(|list| list.iter())
                .map(|limit| (limit.tracker.item.id, limit.today.today))
                .filter(|day| !state.meals.contains_key(day))
                .collect()
        };
        for (id, day) in days {
            {
                let mut state = self.inner.state.borrow_mut();
                // Yesterday's meals are no longer read.
                state.meals.retain(|(limit, _), (_, handle)| {
                    let stays = *limit != id;
                    if !stays && let Some(handle) = handle.take() {
                        handle.abort();
                    }
                    stays
                });
                state.meals.insert((id, day), (None, None));
            }
            let handle = self.watch(
                lifestyle::meals(id, day),
                Box::new(move |panel, _, data| {
                    if let Some(entry) = panel.inner.state.borrow_mut().meals.get_mut(&(id, day))
                        && data.is_some()
                    {
                        entry.0 = data;
                    }
                }),
            );
            if let Some(entry) = self.inner.state.borrow_mut().meals.get_mut(&(id, day)) {
                entry.1 = handle;
            }
        }
    }

    /// Follows `query` for as long as the session lasts; at its end everything is forgotten.
    fn watch<T: Data>(&self, query: Query<T>, arrived: Arrived<W, T>) -> Option<JoinHandle<()>> {
        let mut observer = self.inner.around.store.observe(&query);
        let weak = Rc::downgrade(&self.inner);
        let started = slint::spawn_local(async move {
            loop {
                let snapshot = observer.snapshot();
                let Some(inner) = weak.upgrade() else {
                    return;
                };
                let panel = Self { inner };
                arrived(&panel, snapshot.status, snapshot.data);
                panel.show();
                drop(panel);
                if !observer.changed().await {
                    break;
                }
            }
            // The session changed: nothing of it stays.
            if let Some(inner) = weak.upgrade() {
                Self { inner }.forget();
            }
        });
        match started {
            Ok(handle) => Some(handle),
            Err(error) => {
                tracing::error!(%error, "a lifestyle module cannot be followed");
                None
            }
        }
    }

    fn stop(&self) {
        let mut state = self.inner.state.borrow_mut();
        let state = &mut *state;
        let lists = state
            .reading
            .values_mut()
            .flat_map(|handles| handles.drain(..));
        let members = state
            .members
            .values_mut()
            .filter_map(|(_, handle)| handle.take());
        let meals = state
            .meals
            .values_mut()
            .filter_map(|(_, handle)| handle.take());
        let all: Vec<JoinHandle<()>> = state
            .following
            .drain(..)
            .chain(lists)
            .chain(members)
            .chain(meals)
            .collect();
        for handle in all {
            handle.abort();
        }
    }

    fn forget(&self) {
        self.stop();
        *self.inner.state.borrow_mut() = State::default();
        self.show();
    }

    fn retry(&self) {
        let mut topics = vec![Topic::Modules];
        for module in [
            Module::Series,
            Module::Books,
            Module::Calories,
            Module::Belongings,
        ] {
            topics.extend(module.topics());
        }
        self.inner.around.store.invalidate(&topics);
    }

    fn language(&self) -> Language {
        self.inner.around.localization.current().language
    }

    /// The tracker `id` and its summary, from the series or books list shown.
    fn progress_of(&self, id: Uuid) -> Option<(String, TrackerSummary)> {
        let state = self.inner.state.borrow();
        let found = |tracker: &TrackerView, progress: &TrackerSummary| {
            (tracker.item.id == id).then(|| (tracker.item.kind.clone(), progress.clone()))
        };
        state
            .series
            .data
            .iter()
            .flat_map(|list| list.iter())
            .find_map(|show| found(&show.tracker, &show.progress))
            .or_else(|| {
                state
                    .books
                    .data
                    .iter()
                    .flat_map(|list| list.iter())
                    .find_map(|book| found(&book.tracker, &book.progress))
            })
    }

    /// Records the part typed for an item.
    fn record(&self, id: &str, typed: &str) {
        let Ok(uuid) = Uuid::parse_str(id) else {
            return;
        };
        let Some((_, progress)) = self.progress_of(uuid) else {
            return;
        };
        let total = lifestyle::total_of(progress.target_value);
        match lifestyle::whole(typed, total) {
            Some(part) => self.save_part(id, part),
            None => {
                let mut state = self.inner.state.borrow_mut();
                let entry = state.items.entry(uuid).or_default();
                entry.wrong = true;
                entry.failed = false;
                drop(state);
                self.show();
            }
        }
    }

    /// Records that the user reached `part` of an item (`M3`).
    fn save_part(&self, id: &str, part: u32) {
        let Ok(id) = Uuid::parse_str(id) else {
            return;
        };
        let Some((kind, _)) = self.progress_of(id) else {
            return;
        };
        let request = CreateEntryRequest {
            value: Decimal::from(part),
            occurred_at: None,
            note: None,
        };
        self.add_entry(id, kind, &request);
    }

    fn add_meal(&self, id: &str, meal: &str, kcal: &str) {
        let Ok(id) = Uuid::parse_str(id) else {
            return;
        };
        let Some(value) = lifestyle::whole(kcal, lifestyle::MOST_KCAL) else {
            let mut state = self.inner.state.borrow_mut();
            let entry = state.items.entry(id).or_default();
            entry.wrong = true;
            entry.failed = false;
            drop(state);
            self.show();
            return;
        };
        let meal = meal.trim();
        let request = CreateEntryRequest {
            value: Decimal::from(value),
            occurred_at: None,
            note: (!meal.is_empty()).then(|| meal.to_owned()),
        };
        self.add_entry(id, lifestyle::CALORIES_KIND.to_owned(), &request);
    }

    /// Adds an entry to the tracker `id`.
    fn add_entry(&self, id: Uuid, kind: String, request: &CreateEntryRequest) {
        let Some(mut submission) = ({
            let mut state = self.inner.state.borrow_mut();
            let entry = state.items.entry(id).or_default();
            if entry.busy {
                None
            } else {
                entry.wrong = false;
                entry.failed = false;
                entry.busy = true;
                Some(std::mem::take(&mut entry.with))
            }
        }) else {
            return;
        };
        self.show();
        let mutation = Mutation::new(Change::post(format!("/trackers/{id}/entries")).json(request))
            .affects(Topic::item(id, kind));
        let store = self.inner.around.store.clone();
        let weak = Rc::downgrade(&self.inner);
        self.spawn(async move {
            let answer: Result<EntryView, ApiError> = store.submit(&mut submission, mutation).await;
            if let Some(inner) = weak.upgrade() {
                Self { inner }.item_settled(id, answer.err(), submission);
            }
        });
    }

    fn item_settled(&self, id: Uuid, error: Option<ApiError>, submission: Submission) {
        {
            let mut state = self.inner.state.borrow_mut();
            let entry = state.items.entry(id).or_default();
            entry.busy = false;
            match error {
                None => {
                    entry.cleared += 1;
                    entry.moving = false;
                }
                Some(error) => {
                    tracing::warn!(area = "lifestyle", code = ?error.failure, "an item was not changed");
                    entry.failed = true;
                    entry.with = submission;
                }
            }
        }
        self.show();
    }

    fn create_progress(&self, name: &str, total: &str) {
        let Some(module) = self.inner.state.borrow().progress else {
            return;
        };
        let kind = self.window_kind();
        let (single, most) = match module {
            Module::Series => (kind == 1, lifestyle::MOST_EPISODES),
            _ => (false, lifestyle::MOST_PARTS),
        };
        let checked = lifestyle::progress_item(name, single, total, most);
        let Some(mut submission) = start(
            &mut self.inner.state.borrow_mut().progress_form,
            checked.as_ref().err().copied(),
        ) else {
            self.show();
            return;
        };
        self.show();
        let Ok((name, parts)) = checked else {
            return;
        };
        let change = match module {
            Module::Series => Change::post("/series").json(&CreateShowRequest {
                name,
                kind: if single {
                    ShowKind::Film
                } else {
                    ShowKind::Series
                },
                episodes: parts,
                team: None,
            }),
            _ => Change::post("/books").json(&CreateBookRequest {
                name,
                kind: if kind == 1 {
                    BookKind::Course
                } else {
                    BookKind::Book
                },
                total: parts.unwrap_or_default(),
                team: None,
            }),
        };
        let mutation = Mutation::new(change)
            .affects(module.topics())
            .affects([Topic::Items]);
        let store = self.inner.around.store.clone();
        let weak = Rc::downgrade(&self.inner);
        self.spawn(async move {
            let answer: Result<Nothing, ApiError> = store.submit(&mut submission, mutation).await;
            if let Some(inner) = weak.upgrade() {
                let panel = Self { inner };
                settled(
                    &mut panel.inner.state.borrow_mut().progress_form,
                    answer.err(),
                    submission,
                );
                panel.show();
            }
        });
    }

    fn window_kind(&self) -> i32 {
        self.inner.window.upgrade().map_or(0, |window| {
            window.global::<LifestylePage<'_>>().get_progress_kind()
        })
    }

    fn create_limit(&self, name: &str, limit: &str) {
        let name = name.trim();
        let wrong = if name.is_empty() {
            Some(LimitWrong::Name)
        } else if lifestyle::whole(limit, lifestyle::MOST_KCAL).is_none() {
            Some(LimitWrong::Limit)
        } else {
            None
        };
        let Some(mut submission) = start(&mut self.inner.state.borrow_mut().limit_form, wrong)
        else {
            self.show();
            return;
        };
        self.show();
        let request = CreateCalorieLimitRequest {
            name: name.to_owned(),
            daily_limit: lifestyle::whole(limit, lifestyle::MOST_KCAL).unwrap_or_default(),
            team: None,
        };
        let mutation = Mutation::new(Change::post("/calories").json(&request))
            .affects(Module::Calories.topics())
            .affects([Topic::Items]);
        let store = self.inner.around.store.clone();
        let weak = Rc::downgrade(&self.inner);
        self.spawn(async move {
            let answer: Result<Nothing, ApiError> = store.submit(&mut submission, mutation).await;
            if let Some(inner) = weak.upgrade() {
                let panel = Self { inner };
                settled(
                    &mut panel.inner.state.borrow_mut().limit_form,
                    answer.err(),
                    submission,
                );
                panel.show();
            }
        });
    }

    fn toggle_move(&self, id: &str) {
        let Ok(id) = Uuid::parse_str(id) else {
            return;
        };
        {
            let mut state = self.inner.state.borrow_mut();
            let entry = state.items.entry(id).or_default();
            entry.moving = !entry.moving;
            entry.place_wrong = None;
            entry.failed = false;
        }
        self.show();
    }

    /// Moves a belonging: its new place is its item's description.
    fn move_thing(&self, id: &str, typed: &str) {
        let Ok(id) = Uuid::parse_str(id) else {
            return;
        };
        let checked = lifestyle::place(typed);
        let Some(mut submission) = ({
            let mut state = self.inner.state.borrow_mut();
            let entry = state.items.entry(id).or_default();
            entry.failed = false;
            entry.place_wrong = checked.as_ref().err().copied();
            if entry.busy || entry.place_wrong.is_some() {
                None
            } else {
                entry.busy = true;
                Some(std::mem::take(&mut entry.with))
            }
        }) else {
            self.show();
            return;
        };
        self.show();
        let Ok(place) = checked else {
            return;
        };
        let mutation = Mutation::new(Change::patch(format!("/items/{id}")).json(
            &UpdateItemRequest {
                title: None,
                description: Some(place),
            },
        ))
        .affects(Topic::item(id, lifestyle::BELONGING_KIND));
        let store = self.inner.around.store.clone();
        let weak = Rc::downgrade(&self.inner);
        self.spawn(async move {
            let answer: Result<Item, ApiError> = store.submit(&mut submission, mutation).await;
            if let Some(inner) = weak.upgrade() {
                Self { inner }.item_settled(id, answer.err(), submission);
            }
        });
    }

    fn create_thing(&self, name: &str, place: &str) {
        let name = name.trim();
        let place = lifestyle::place(place);
        let wrong = if name.is_empty() {
            Some(ThingWrong::Name)
        } else {
            place.as_ref().err().map(|wrong| ThingWrong::Place(*wrong))
        };
        let Some(mut submission) = start(&mut self.inner.state.borrow_mut().thing_form, wrong)
        else {
            self.show();
            return;
        };
        self.show();
        let Ok(place) = place else {
            return;
        };
        let request = CreateBelongingRequest {
            name: name.to_owned(),
            place,
            team: None,
        };
        let mutation = Mutation::new(Change::post("/belongings").json(&request))
            .affects(Module::Belongings.topics())
            .affects([Topic::Items]);
        let store = self.inner.around.store.clone();
        let weak = Rc::downgrade(&self.inner);
        self.spawn(async move {
            let answer: Result<Nothing, ApiError> = store.submit(&mut submission, mutation).await;
            if let Some(inner) = weak.upgrade() {
                let panel = Self { inner };
                settled(
                    &mut panel.inner.state.borrow_mut().thing_form,
                    answer.err(),
                    submission,
                );
                panel.show();
            }
        });
    }

    fn spawn(&self, work: impl std::future::Future<Output = ()> + 'static) {
        if let Err(error) = slint::spawn_local(work) {
            tracing::error!(%error, "a lifestyle change cannot start");
        }
    }

    fn show(&self) {
        let Some(window) = self.inner.window.upgrade() else {
            return;
        };
        let model = window.global::<LifestylePage<'_>>();
        let language = self.language();
        let on = |module| self.on(module);
        let state = self.inner.state.borrow();
        show_progress(&model, &state, language, state.progress.map(on));
        show_calories(&model, &state, language, on(Module::Calories));
        show_belongings(&model, &state, language, on(Module::Belongings));
    }
}

type Arrived<W, T> = Box<dyn Fn(&LifestylePanel<W>, Status, Option<Arc<T>>)>;

/// Checks a form before sending it: what is wrong is shown and nothing is sent. Otherwise the
/// form is busy and its submission is handed out.
fn start<E>(form: &mut Form<E>, wrong: Option<E>) -> Option<Submission> {
    if form.busy {
        return None;
    }
    form.failed = false;
    form.wrong = wrong;
    if form.wrong.is_some() {
        return None;
    }
    form.busy = true;
    Some(std::mem::take(&mut form.with))
}

fn settled<E>(form: &mut Form<E>, error: Option<ApiError>, submission: Submission) {
    form.busy = false;
    match error {
        None => form.created += 1,
        Some(error) => {
            tracing::warn!(area = "lifestyle", code = ?error.failure, "nothing new was saved");
            form.failed = true;
            form.with = submission;
        }
    }
}

/// A text of a progress module, `<series|books>.<name>`.
fn said(module: Module, name: &str) -> Key {
    Key::find(&format!("{}.{name}", module.key())).unwrap_or(key!("common.loading"))
}

/// Writes a whole number of parts or kcal.
fn whole(value: Decimal) -> String {
    value.trunc().to_i64().unwrap_or_default().to_string()
}

/// The series or books screen (`M3`, `AK5`).
fn show_progress(
    model: &LifestylePage<'_>,
    state: &State,
    language: Language,
    on: Option<Option<bool>>,
) {
    let Some(module) = state.progress else {
        return;
    };
    let on = on.flatten();
    let (items, failed): (Vec<(&TrackerView, &TrackerSummary, String, bool)>, bool) = match module {
        Module::Series => (
            state
                .series
                .data
                .iter()
                .flat_map(|list| list.iter())
                .map(|show| {
                    let film = show.kind == ShowKind::Film;
                    let kind = if film {
                        "series.kinds.film"
                    } else {
                        "series.kinds.series"
                    };
                    (&show.tracker, &show.progress, kind.to_owned(), film)
                })
                .collect(),
            state.series.failed(),
        ),
        _ => (
            state
                .books
                .data
                .iter()
                .flat_map(|list| list.iter())
                .map(|book| {
                    let kind = match book.kind {
                        BookKind::Book => "books.kinds.book",
                        BookKind::Course => "books.kinds.course",
                    };
                    (&book.tracker, &book.progress, kind.to_owned(), false)
                })
                .collect(),
            state.books.failed(),
        ),
    };
    let read = match module {
        Module::Series => state.series.data.is_some(),
        _ => state.books.data.is_some(),
    };
    model.set_progress_off(on == Some(false));
    model.set_progress_loading(on == Some(true) && !read && !failed);
    model.set_progress_failed(on == Some(true) && failed);
    let text = |name: &str| language.text(said(module, name));
    let fill = |name: &str, values: &[(&str, &str)]| language.fill(said(module, name), values);
    model.set_progress_items(rows(items.into_iter().map(
        |(tracker, progress, kind, single)| {
            let item = &tracker.item;
            let name = item.title.as_str();
            let total = lifestyle::total_of(progress.target_value);
            let mine = lifestyle::my_part(&progress.people, state.me);
            let next = lifestyle::next_part(&progress.people, progress.target_value, state.me);
            let (part, total_text, next_text) =
                (mine.to_string(), total.to_string(), next.to_string());
            let done = if single { mine >= 1 } else { mine >= total };
            let status = if single {
                text(if done {
                    "youDidSingle"
                } else {
                    "singleNotDone"
                })
                .to_owned()
            } else if done {
                fill("finished", &[("total", &total_text)])
            } else if mine == 0 {
                fill("notStarted", &[("total", &total_text)])
            } else {
                fill("youAt", &[("part", &part), ("total", &total_text)])
            };
            let entry = state.items.get(&item.id);
            let names = lifestyle::names(
                state
                    .members
                    .get(&item.id)
                    .and_then(|(members, _)| members.as_deref()),
            );
            let people = lifestyle::together(&progress.people, state.me, &names);
            ProgressLine {
                id: item.id.to_string().into(),
                name: name.into(),
                kind: Key::find(&kind).map_or("", |key| language.text(key)).into(),
                single,
                done,
                status: status.into(),
                share: lifestyle::share(mine, total),
                next: i32::try_from(next).unwrap_or_default(),
                next_text: fill("next", &[("part", &next_text)]).into(),
                next_label: fill("nextOf", &[("part", &next_text), ("name", name)]).into(),
                part_label: fill("partFor", &[("name", name)]).into(),
                save_label: fill("saveOf", &[("name", name)]).into(),
                mark_label: fill("markSingleOf", &[("name", name)]).into(),
                details_label: fill("detailsOf", &[("name", name)]).into(),
                wrong: if entry.is_some_and(|entry| entry.wrong) {
                    fill("errors.part", &[("total", &total_text)]).into()
                } else {
                    SharedString::new()
                },
                busy: entry.is_some_and(|entry| entry.busy),
                failed: entry.is_some_and(|entry| entry.failed),
                cleared: entry.map_or(0, |entry| entry.cleared),
                people: rows(people.into_iter().map(|along| {
                    let who = if along.you {
                        text("you").to_owned()
                    } else {
                        along
                            .name
                            .unwrap_or_else(|| text("formerMember").to_owned())
                    };
                    AlongLine {
                        name: who.into(),
                        at: if single {
                            text("singleDone").into()
                        } else {
                            fill(
                                "partOf",
                                &[("part", &along.part.to_string()), ("total", &total_text)],
                            )
                            .into()
                        },
                        share: lifestyle::share(along.part, total),
                    }
                })),
            }
        },
    )));
    let (kinds, totals, single_kind): (Vec<&str>, Vec<&str>, i32) = match module {
        Module::Series => (
            vec!["series.kinds.series", "series.kinds.film"],
            vec!["series.total.series", "series.total.series"],
            1,
        ),
        _ => (
            vec!["books.kinds.book", "books.kinds.course"],
            vec!["books.total.book", "books.total.course"],
            -1,
        ),
    };
    let found = |name: &&str| Key::find(name).map_or("", |key| language.text(key));
    model.set_progress_kinds(rows(kinds.iter().map(|name| TabItem {
        text: found(name).into(),
        ..TabItem::default()
    })));
    model.set_progress_total_labels(rows(
        totals.iter().map(|name| SharedString::from(found(name))),
    ));
    model.set_progress_single_kind(single_kind);
    let form = &state.progress_form;
    let error = |wrong: Wrong| match form.wrong {
        Some(it) if it == wrong => language
            .text(said(
                module,
                match wrong {
                    Wrong::Name => "errors.required",
                    Wrong::Total => "errors.total",
                },
            ))
            .into(),
        _ => SharedString::new(),
    };
    model.set_progress_name_error(error(Wrong::Name));
    model.set_progress_total_error(error(Wrong::Total));
    model.set_progress_creating(form.busy);
    model.set_progress_create_failed(form.failed);
    model.set_progress_created(form.created);
}

/// The calorie screen: today against the daily limit (`M3`, `K2`).
fn show_calories(model: &LifestylePage<'_>, state: &State, language: Language, on: Option<bool>) {
    let read = &state.calories;
    model.set_calories_off(on == Some(false));
    model.set_calories_loading(on == Some(true) && read.data.is_none() && !read.failed());
    model.set_calories_failed(on == Some(true) && read.failed());
    model.set_calories(rows(read.data.iter().flat_map(|list| list.iter()).map(
        |limit| {
            let item = &limit.tracker.item;
            let today = &limit.today;
            let entry = state.items.get(&item.id);
            let meals = state
                .meals
                .get(&(item.id, today.today))
                .and_then(|(meals, _)| meals.as_deref());
            CalorieLine {
                id: item.id.to_string().into(),
                name: item.title.as_str().into(),
                today: language
                    .fill(
                        key!("calories.todayOf"),
                        &[
                            ("value", &whole(today.value.unwrap_or_default())),
                            ("limit", &whole(today.target_value)),
                        ],
                    )
                    .into(),
                share: share(today.value, today.target_value),
                over: today.over_limit,
                note: if today.over_limit {
                    language.fill(
                        key!("calories.over"),
                        &[("value", &whole(today.exceeded_by))],
                    )
                } else {
                    language.fill(key!("calories.left"), &[("value", &whole(today.remaining))])
                }
                .into(),
                meals: rows(
                    meals
                        .into_iter()
                        .flat_map(|page| page.items.iter())
                        .map(|meal| MealLine {
                            name: meal
                                .note
                                .as_deref()
                                .unwrap_or_else(|| language.text(key!("calories.meal")))
                                .into(),
                            kcal: language
                                .fill(key!("calories.kcal"), &[("value", &whole(meal.value))])
                                .into(),
                        }),
                ),
                wrong: entry.is_some_and(|entry| entry.wrong),
                busy: entry.is_some_and(|entry| entry.busy),
                failed: entry.is_some_and(|entry| entry.failed),
                cleared: entry.map_or(0, |entry| entry.cleared),
            }
        },
    )));
    let form = &state.limit_form;
    model.set_calorie_name_error(if form.wrong == Some(LimitWrong::Name) {
        language.text(key!("calories.errors.name")).into()
    } else {
        SharedString::new()
    });
    model.set_calorie_limit_error(if form.wrong == Some(LimitWrong::Limit) {
        language.text(key!("calories.errors.limit")).into()
    } else {
        SharedString::new()
    });
    model.set_calorie_creating(form.busy);
    model.set_calorie_create_failed(form.failed);
}

/// How full a day is, 0 to 1.
fn share(value: Option<Decimal>, limit: Decimal) -> f32 {
    let value = value.unwrap_or_default();
    if limit <= Decimal::ZERO {
        return 0.0;
    }
    (value / limit).to_f32().unwrap_or_default().clamp(0.0, 1.0)
}

fn place_text(wrong: PlaceWrong, language: Language) -> &'static str {
    language.text(match wrong {
        PlaceWrong::Required => key!("belongings.errors.required"),
        PlaceWrong::Long => key!("belongings.errors.long"),
    })
}

/// The belongings by place, filtered by what was typed (`M3`).
fn show_belongings(model: &LifestylePage<'_>, state: &State, language: Language, on: Option<bool>) {
    let read = &state.belongings;
    model.set_belongings_off(on == Some(false));
    model.set_belongings_loading(on == Some(true) && read.data.is_none() && !read.failed());
    model.set_belongings_failed(on == Some(true) && read.failed());
    let all = read.data.as_deref().map_or(&[][..], Vec::as_slice);
    model.set_has_things(!all.is_empty());
    let known = lifestyle::places(all);
    let shown = lifestyle::matching(all, &state.query);
    model.set_places(rows(lifestyle::by_place(&shown).into_iter().map(
        |(place, things)| PlaceGroup {
            place: place.as_str().into(),
            things: rows(things.into_iter().map(|thing| {
                let entry = state.items.get(&thing.item.id);
                ThingLine {
                    id: thing.item.id.to_string().into(),
                    name: thing.item.title.as_str().into(),
                    moving: entry.is_some_and(|entry| entry.moving),
                    error: entry
                        .and_then(|entry| entry.place_wrong)
                        .map_or("", |wrong| place_text(wrong, language))
                        .into(),
                    busy: entry.is_some_and(|entry| entry.busy),
                    failed: entry.is_some_and(|entry| entry.failed),
                    places: rows(
                        known
                            .iter()
                            .filter(|known| **known != thing.place)
                            .map(|known| SharedString::from(known.as_str())),
                    ),
                }
            })),
        },
    )));
    model.set_known_places(rows(
        known.iter().map(|known| SharedString::from(known.as_str())),
    ));
    let form = &state.thing_form;
    model.set_thing_name_error(if form.wrong == Some(ThingWrong::Name) {
        language.text(key!("belongings.errors.name")).into()
    } else {
        SharedString::new()
    });
    model.set_thing_place_error(match form.wrong {
        Some(ThingWrong::Place(wrong)) => place_text(wrong, language).into(),
        _ => SharedString::new(),
    });
    model.set_thing_creating(form.busy);
    model.set_thing_create_failed(form.failed);
    model.set_thing_created(form.created);
}

fn rows<T: Clone + 'static>(rows: impl Iterator<Item = T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(rows.collect::<Vec<_>>()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_progress_text_exists_for_both_modules() {
        let names = [
            "youAt",
            "notStarted",
            "finished",
            "next",
            "nextOf",
            "partFor",
            "saveOf",
            "markSingleOf",
            "detailsOf",
            "youDidSingle",
            "singleNotDone",
            "singleDone",
            "partOf",
            "you",
            "formerMember",
            "errors.required",
            "errors.total",
            "errors.part",
        ];
        for module in [Module::Series, Module::Books] {
            for name in names {
                let full = format!("{}.{name}", module.key());
                assert!(Key::find(&full).is_some(), "{full}");
            }
        }
        for name in [
            "series.kinds.series",
            "series.kinds.film",
            "series.total.series",
            "books.kinds.book",
            "books.kinds.course",
            "books.total.book",
            "books.total.course",
        ] {
            assert!(Key::find(name).is_some(), "{name}");
        }
    }

    #[test]
    fn a_day_is_full_up_to_its_limit() {
        assert_eq!(share(Some(Decimal::from(500)), Decimal::from(2000)), 0.25);
        assert_eq!(share(Some(Decimal::from(3000)), Decimal::from(2000)), 1.0);
        assert_eq!(share(None, Decimal::ZERO), 0.0);
        assert_eq!(whole("1200.00".parse().unwrap_or_default()), "1200");
    }
}
