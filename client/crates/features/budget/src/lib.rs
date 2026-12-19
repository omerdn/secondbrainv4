//! The budget module (T8.7.5, PRD `M1`, `M2`, `K2`, ADR-0025). The screen is
//! `ui/slint/features/budget`.
//!
//! - Which extra modules the user may use is followed from sign-in; the app shows the screens of
//!   those that are on and offers no other (`M1`).
//! - While the budget is off, nothing of it is read and the screen says how to turn it on.
//! - Amounts are [`Decimal`]s from what is typed to the server and back; they are never floats.
//!
//! Everything here runs on the interface thread; the [`Store`] does the waiting.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use chrono::NaiveDate;
use client_core::api::{ApiError, Change, Submission};
use client_core::budget::{self, Field, Wrong};
use client_core::contracts::finance::{
    BudgetCategory, BudgetOverview, CreateBudgetCategoryRequest, CreateSubscriptionRequest, Every,
    Subscription,
};
use client_core::contracts::items::ModuleState;
use client_core::contracts::tracking::{CreateEntryRequest, EntryView};
use client_core::i18n::{Language, Locale, Localization};
use client_core::key;
use client_core::modules;
use client_core::state::{Data, Mutation, Query, Status, Store, Topic};
use client_ui::budget::{BudgetChoice, BudgetLine, BudgetPage, Day, SubscriptionLine, TabItem};
use rust_decimal::Decimal;
use slint::{ComponentHandle, Global, JoinHandle, ModelRc, SharedString, VecModel, Weak};
use uuid::Uuid;

/// The module's key on the server.
const MODULE: &str = "budget";

/// What the screen needs from the app.
pub struct Surroundings {
    pub store: Store,
    pub localization: Localization,
    /// The keys of the modules the user may use now, whenever they change.
    pub modules_changed: Rc<dyn Fn(Vec<String>)>,
    /// Opens a category's history: it is a tracker (ADR-0025).
    pub history: Rc<dyn Fn(Uuid)>,
    /// Opens the settings, where the module is turned on.
    pub settings: Rc<dyn Fn()>,
}

/// Fills `BudgetPage` and answers it. Clones share the same state.
pub struct BudgetPanel<W: ComponentHandle + 'static> {
    inner: Rc<Inner<W>>,
}

impl<W: ComponentHandle + 'static> Clone for BudgetPanel<W> {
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

#[derive(Default)]
struct State {
    signed_in: bool,
    modules: Option<Arc<Vec<ModuleState>>>,
    following: Vec<JoinHandle<()>>,
    /// The screen has been opened: only then is the budget read.
    wanted: bool,
    reading: Vec<JoinHandle<()>>,
    overview: Option<Arc<BudgetOverview>>,
    overview_status: Option<Status>,
    subscriptions: Option<Arc<Vec<Subscription>>>,
    subscriptions_status: Option<Status>,
    spending: HashMap<Uuid, Spending>,
    category: Form,
    subscription: Form,
    /// The category a new subscription goes to, as chosen.
    chosen: Option<Uuid>,
}

#[derive(Default)]
struct Spending {
    busy: bool,
    wrong: bool,
    failed: bool,
    cleared: i32,
    with: Submission,
}

/// A form for something new.
#[derive(Default)]
struct Form {
    wrong: Option<(Field, Wrong)>,
    busy: bool,
    failed: bool,
    created: i32,
    with: Submission,
}

impl<W> BudgetPanel<W>
where
    W: ComponentHandle + 'static,
    for<'a> BudgetPage<'a>: Global<'a, W>,
{
    /// Connects `BudgetPage` in `window`. Nothing is read until [`follow`](Self::follow).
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
        let model = window.global::<BudgetPage<'_>>();
        let on = with.clone();
        model.on_retry(move || on(&|panel| panel.retry()));
        let on = with.clone();
        model.on_open_settings(move || on(&|panel| (panel.inner.around.settings)()));
        let on = with.clone();
        model.on_history(move |id| {
            on(&|panel| {
                if let Ok(id) = Uuid::parse_str(&id) {
                    (panel.inner.around.history)(id);
                }
            });
        });
        let on = with.clone();
        model.on_spend(move |id, amount| on(&|panel| panel.spend(&id, &amount)));
        let on = with.clone();
        model.on_create_category(move |name, limit| {
            on(&|panel| panel.create_category(&name, &limit));
        });
        let on = with.clone();
        model.on_choose_category(move |id| {
            on(&|panel| {
                panel.inner.state.borrow_mut().chosen = Uuid::parse_str(&id).ok();
                panel.show();
            });
        });
        model.on_create_subscription(move |name, amount, first, unfinished, remind| {
            with(&|panel| panel.create_subscription(&name, &amount, &first, unfinished, &remind));
        });
        panel
    }

    /// Starts with a user signed in: which modules are on is followed from now on.
    pub fn follow(&self) {
        self.stop();
        *self.inner.state.borrow_mut() = State {
            signed_in: true,
            ..State::default()
        };
        let watched = self.watch(modules::modules(), |state, _, data| {
            if data.is_some() {
                state.modules = data;
            }
        });
        self.inner.state.borrow_mut().following.extend(watched);
        self.show();
    }

    /// The screen is in sight: the budget is read, if the module is on.
    pub fn open(&self) {
        self.inner.state.borrow_mut().wanted = true;
        self.read();
        self.show();
    }

    /// Whether the module is on for the user; `None` until the server has said.
    fn on(&self) -> Option<bool> {
        let state = self.inner.state.borrow();
        let modules = state.modules.as_ref()?;
        Some(modules::available(modules).iter().any(|key| key == MODULE))
    }

    /// Reads the budget while the screen is wanted and the module is on; lets it go once it is off.
    fn read(&self) {
        let on = self.on() == Some(true);
        let start = {
            let mut state = self.inner.state.borrow_mut();
            if !on {
                for handle in state.reading.drain(..) {
                    handle.abort();
                }
                state.overview = None;
                state.overview_status = None;
                state.subscriptions = None;
                state.subscriptions_status = None;
            }
            on && state.wanted && state.signed_in && state.reading.is_empty()
        };
        if !start {
            return;
        }
        let mut watched: Vec<JoinHandle<()>> = Vec::new();
        watched.extend(self.watch(budget::overview(), |state, status, data| {
            state.overview_status = Some(status);
            if data.is_some() {
                state.overview = data;
            }
        }));
        watched.extend(self.watch(budget::subscriptions(), |state, status, data| {
            state.subscriptions_status = Some(status);
            if data.is_some() {
                state.subscriptions = data;
            }
        }));
        self.inner.state.borrow_mut().reading = watched;
    }

    /// Follows `query` for as long as the session lasts; at its end everything is forgotten.
    fn watch<T: Data>(
        &self,
        query: Query<T>,
        arrived: fn(&mut State, Status, Option<Arc<T>>),
    ) -> Option<JoinHandle<()>> {
        let mut observer = self.inner.around.store.observe(&query);
        let weak = Rc::downgrade(&self.inner);
        let started = slint::spawn_local(async move {
            loop {
                let snapshot = observer.snapshot();
                let Some(inner) = weak.upgrade() else {
                    return;
                };
                let before = inner.state.borrow().modules.clone();
                arrived(
                    &mut inner.state.borrow_mut(),
                    snapshot.status,
                    snapshot.data,
                );
                let panel = Self { inner };
                let now = panel.inner.state.borrow().modules.clone();
                if let Some(modules) =
                    now.filter(|now| !before.as_ref().is_some_and(|was| Arc::ptr_eq(was, now)))
                {
                    (panel.inner.around.modules_changed)(modules::available(&modules));
                    panel.read();
                }
                panel.show();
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
                tracing::error!(%error, "the budget cannot be followed");
                None
            }
        }
    }

    fn stop(&self) {
        let mut state = self.inner.state.borrow_mut();
        let state = &mut *state;
        for handle in state.following.drain(..).chain(state.reading.drain(..)) {
            handle.abort();
        }
    }

    fn forget(&self) {
        self.stop();
        *self.inner.state.borrow_mut() = State::default();
        (self.inner.around.modules_changed)(Vec::new());
        self.show();
    }

    fn retry(&self) {
        self.inner
            .around
            .store
            .invalidate(&[Topic::kind(budget::CATEGORY_KIND), Topic::Modules]);
    }

    fn language(&self) -> Language {
        self.inner.around.localization.current().language
    }

    /// Adds a spending to a category (`K1`).
    fn spend(&self, id: &str, typed: &str) {
        let Ok(id) = Uuid::parse_str(id) else {
            return;
        };
        let value = budget::money(typed, self.language());
        let (value, mut submission) = {
            let mut state = self.inner.state.borrow_mut();
            let spending = state.spending.entry(id).or_default();
            if spending.busy {
                return;
            }
            spending.failed = false;
            let Ok(value) = value else {
                spending.wrong = true;
                drop(state);
                self.show();
                return;
            };
            spending.wrong = false;
            spending.busy = true;
            (value, std::mem::take(&mut spending.with))
        };
        self.show();
        let request = CreateEntryRequest {
            value,
            occurred_at: None,
            note: None,
        };
        let mutation =
            Mutation::new(Change::post(format!("/trackers/{id}/entries")).json(&request))
                .affects(Topic::item(id, budget::CATEGORY_KIND));
        let store = self.inner.around.store.clone();
        let weak = Rc::downgrade(&self.inner);
        self.spawn(async move {
            let answer: Result<EntryView, ApiError> = store.submit(&mut submission, mutation).await;
            let Some(inner) = weak.upgrade() else {
                return;
            };
            {
                let mut state = inner.state.borrow_mut();
                let spending = state.spending.entry(id).or_default();
                spending.busy = false;
                match answer {
                    Ok(_) => spending.cleared += 1,
                    Err(error) => {
                        tracing::warn!(area = "budget", code = ?error.failure, "a spending was not added");
                        spending.failed = true;
                        spending.with = submission;
                    }
                }
            }
            Self { inner }.show();
        });
    }

    fn create_category(&self, name: &str, limit: &str) {
        let checked = budget::category(name, limit, self.language());
        let Some(mut submission) = self.start(Which::Category, checked.as_ref().err().copied())
        else {
            return;
        };
        let Ok(category) = checked else {
            return;
        };
        let request = CreateBudgetCategoryRequest {
            name: category.name,
            monthly_limit: category.limit,
            team: None,
        };
        let mutation = Mutation::new(Change::post("/budget/categories").json(&request))
            .affects([Topic::kind(budget::CATEGORY_KIND), Topic::Items]);
        let store = self.inner.around.store.clone();
        let weak = Rc::downgrade(&self.inner);
        self.spawn(async move {
            let answer: Result<BudgetCategory, ApiError> =
                store.submit(&mut submission, mutation).await;
            if let Some(inner) = weak.upgrade() {
                Self { inner }.settled(Which::Category, answer.err(), submission);
            }
        });
    }

    fn create_subscription(
        &self,
        name: &str,
        amount: &str,
        first: &Day,
        unfinished: bool,
        remind: &str,
    ) {
        let every = match self.window_every() {
            1 => Every::Year,
            _ => Every::Month,
        };
        let category = {
            let state = self.inner.state.borrow();
            budget::chosen_category(state.chosen, &category_ids(&state))
        };
        let typed = budget::Typed {
            name,
            amount,
            first_renewal: date_of(first),
            unfinished_day: unfinished,
            remind_days: remind,
            category,
        };
        let checked = budget::subscription(&typed, self.language());
        let Some(mut submission) = self.start(Which::Subscription, checked.as_ref().err().copied())
        else {
            return;
        };
        let Ok(subscription) = checked else {
            return;
        };
        let request = CreateSubscriptionRequest {
            name: subscription.name,
            amount: subscription.amount,
            every,
            first_renewal: subscription.first_renewal,
            category_id: subscription.category,
            remind_days: subscription.remind_days,
            team: None,
        };
        let mutation = Mutation::new(Change::post("/budget/subscriptions").json(&request))
            .affects([Topic::kind(budget::SUBSCRIPTION_KIND), Topic::Items]);
        let store = self.inner.around.store.clone();
        let weak = Rc::downgrade(&self.inner);
        self.spawn(async move {
            let answer: Result<Subscription, ApiError> =
                store.submit(&mut submission, mutation).await;
            if let Some(inner) = weak.upgrade() {
                Self { inner }.settled(Which::Subscription, answer.err(), submission);
            }
        });
    }

    fn window_every(&self) -> i32 {
        self.inner
            .window
            .upgrade()
            .map_or(0, |window| window.global::<BudgetPage<'_>>().get_every())
    }

    /// Checks a form before sending it: what is wrong is shown and nothing is sent. Otherwise the
    /// form is busy and its submission is handed out.
    fn start(&self, which: Which, wrong: Option<(Field, Wrong)>) -> Option<Submission> {
        let submission = {
            let mut state = self.inner.state.borrow_mut();
            let form = state.form(which);
            if form.busy {
                return None;
            }
            form.failed = false;
            form.wrong = wrong;
            if wrong.is_some() {
                None
            } else {
                form.busy = true;
                Some(std::mem::take(&mut form.with))
            }
        };
        self.show();
        submission
    }

    fn settled(&self, which: Which, error: Option<ApiError>, submission: Submission) {
        {
            let mut state = self.inner.state.borrow_mut();
            let form = state.form(which);
            form.busy = false;
            match error {
                None => form.created += 1,
                Some(error) => {
                    tracing::warn!(area = "budget", code = ?error.failure, "nothing new was saved");
                    form.failed = true;
                    form.with = submission;
                }
            }
        }
        self.show();
    }

    fn spawn(&self, work: impl std::future::Future<Output = ()> + 'static) {
        if let Err(error) = slint::spawn_local(work) {
            tracing::error!(%error, "a budget change cannot start");
        }
    }

    fn show(&self) {
        let Some(window) = self.inner.window.upgrade() else {
            return;
        };
        let model = window.global::<BudgetPage<'_>>();
        let locale = self.inner.around.localization.current();
        let on = self.on();
        let state = self.inner.state.borrow();
        model.set_off(on == Some(false));
        show_overview(&model, &state, locale.language, on == Some(true));
        show_subscriptions(&model, &state, locale);
    }
}

#[derive(Clone, Copy)]
enum Which {
    Category,
    Subscription,
}

impl State {
    fn form(&mut self, which: Which) -> &mut Form {
        match which {
            Which::Category => &mut self.category,
            Which::Subscription => &mut self.subscription,
        }
    }
}

fn category_ids(state: &State) -> Vec<Uuid> {
    state
        .overview
        .iter()
        .flat_map(|overview| overview.categories.iter())
        .map(|category| category.tracker.item.id)
        .collect()
}

/// This month against the limits (`K2`).
fn show_overview(model: &BudgetPage<'_>, state: &State, language: Language, on: bool) {
    let overview = state.overview.as_deref();
    let failed = matches!(state.overview_status, Some(Status::Failed(_)));
    model.set_loading(state.signed_in && overview.is_none() && !failed && on);
    model.set_failed(overview.is_none() && failed);
    let money = |value: Decimal| budget::amount_text(value, language);
    let spent_of = |spent: Decimal, limit: Decimal| {
        language.fill(
            key!("budget.spentOf"),
            &[("spent", &money(spent)), ("limit", &money(limit))],
        )
    };
    let left = |value: Decimal| language.fill(key!("budget.left"), &[("value", &money(value))]);
    let categories = overview.map_or(&[][..], |overview| overview.categories.as_slice());
    model.set_has_categories(!categories.is_empty());
    if let Some(overview) = overview {
        model.set_total_spent(spent_of(overview.total_spent, overview.total_limit).into());
        model.set_total_share(budget::share(
            Some(overview.total_spent),
            overview.total_limit,
        ));
        model.set_total_over(overview.total_spent > overview.total_limit);
        model.set_total_left(left(overview.total_remaining).into());
        model.set_over_count(if overview.over_limit > 0 {
            language
                .count(
                    key!("budget.categoriesOver"),
                    i64::from(overview.over_limit),
                    &[],
                )
                .into()
        } else {
            SharedString::new()
        });
    }
    model.set_categories(rows(categories.iter().map(|category| {
        let item = &category.tracker.item;
        let month = &category.month;
        let spending = state.spending.get(&item.id);
        BudgetLine {
            id: item.id.to_string().into(),
            name: item.title.as_str().into(),
            spent: spent_of(month.value.unwrap_or_default(), month.target_value).into(),
            share: budget::share(month.value, month.target_value),
            over: month.over_limit,
            note: if month.over_limit {
                language.fill(key!("budget.over"), &[("value", &money(month.exceeded_by))])
            } else {
                left(month.remaining)
            }
            .into(),
            wrong: spending.is_some_and(|spending| spending.wrong),
            busy: spending.is_some_and(|spending| spending.busy),
            failed: spending.is_some_and(|spending| spending.failed),
            cleared: spending.map_or(0, |spending| spending.cleared),
        }
    })));
    let form = &state.category;
    let error = |field| match form.wrong {
        Some((wrong_field, wrong)) if wrong_field == field => {
            language.text(wrong.category_text()).into()
        }
        _ => SharedString::new(),
    };
    model.set_category_name_error(error(Field::Name));
    model.set_category_limit_error(error(Field::Amount));
    model.set_creating_category(form.busy);
    model.set_category_failed(form.failed);
    model.set_category_created(form.created);
}

/// The subscriptions and the form for a new one (`M2`).
fn show_subscriptions(model: &BudgetPage<'_>, state: &State, locale: Locale) {
    let language = locale.language;
    let failed = matches!(state.subscriptions_status, Some(Status::Failed(_)));
    let list = state.subscriptions.as_deref();
    model.set_subscriptions_loading(list.is_none() && !failed && !state.reading.is_empty());
    model.set_subscriptions_failed(list.is_none() && failed);
    let names: HashMap<Uuid, &str> = state
        .overview
        .iter()
        .flat_map(|overview| overview.categories.iter())
        .map(|category| {
            (
                category.tracker.item.id,
                category.tracker.item.title.as_str(),
            )
        })
        .collect();
    model.set_subscriptions(rows(list.into_iter().flatten().map(|subscription| {
        SubscriptionLine {
            name: subscription.item.title.as_str().into(),
            fee: budget::fee_text(subscription, language).into(),
            next: match subscription.next_renewal {
                Some(day) => language
                    .fill(
                        key!("budget.subscriptions.next"),
                        &[("date", &locale.day(day))],
                    )
                    .into(),
                None => language.text(key!("budget.subscriptions.noNext")).into(),
            },
            note: budget::subscription_note(
                subscription,
                names.get(&subscription.category_id).copied(),
                language,
            )
            .into(),
        }
    })));
    model.set_every_options(rows(
        [
            key!("budget.subscriptions.every.month"),
            key!("budget.subscriptions.every.year"),
        ]
        .into_iter()
        .map(|key| TabItem {
            text: language.text(key).into(),
            ..TabItem::default()
        }),
    ));
    let ids = category_ids(state);
    let chosen = budget::chosen_category(state.chosen, &ids);
    model.set_category_choices(rows(ids.iter().map(|id| BudgetChoice {
        id: id.to_string().into(),
        name: names.get(id).copied().unwrap_or_default().into(),
        on: chosen == Some(*id),
    })));
    let form = &state.subscription;
    let error = |field| match form.wrong {
        Some((wrong_field, wrong)) if wrong_field == field => {
            language.text(wrong.subscription_text()).into()
        }
        _ => SharedString::new(),
    };
    model.set_subscription_name_error(error(Field::Name));
    model.set_subscription_amount_error(error(Field::Amount));
    model.set_subscription_day_error(error(Field::FirstRenewal));
    model.set_subscription_remind_error(error(Field::RemindDays));
    model.set_subscription_category_error(error(Field::Category));
    model.set_creating_subscription(form.busy);
    model.set_subscription_failed(form.failed);
    model.set_subscription_created(form.created);
}

fn date_of(day: &Day) -> Option<NaiveDate> {
    let part = |value| u32::try_from(value).ok();
    NaiveDate::from_ymd_opt(day.year, part(day.month)?, part(day.day)?).filter(|_| day.year > 0)
}

fn rows<T: Clone + 'static>(rows: impl Iterator<Item = T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(rows.collect::<Vec<_>>()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_day_from_the_field_is_a_date() {
        let day = Day {
            year: 2027,
            month: 1,
            day: 5,
        };
        assert_eq!(date_of(&day), NaiveDate::from_ymd_opt(2027, 1, 5));
        assert_eq!(date_of(&Day::default()), None);
    }
}
