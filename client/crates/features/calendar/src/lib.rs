//! The Takvim screen (T8.5.8, PRD `C1`): task dates, routine occurrences and goal ranges in day,
//! week and month views. The screen is in `ui/slint/features/calendar`; which day each thing falls
//! on is worked out in [`client_core::calendar`].
//!
//! - The days come from the server as calendar dates, so only today depends on the device's time
//!   zone; a routine's dates are already in its own zone.
//! - The tag filter (`E6`) narrows all three kinds.
//! - A month cell opens its day; an entry opens its item over the item's own screen, as search
//!   does: the calendar only lists what lives elsewhere.
//!
//! Everything runs on the interface thread; the [`Store`] does the waiting.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use chrono::{Local, NaiveDate};
use client_core::calendar::{self, Entry, EntryKind, Running, View};
use client_core::clock::Clock;
use client_core::contracts::today::Calendar;
use client_core::i18n::{DayStyle, Language, Localization, Width};
use client_core::key;
use client_core::state::{Snapshot, Status, Store};
use client_core::tags::TagFilter;
use client_ui::calendar::{CalendarDayRow, CalendarEntryRow, CalendarPage, TabItem};
use slint::{ComponentHandle, Global, JoinHandle, ModelRc, VecModel, Weak};
use uuid::Uuid;

/// How many entries a month cell lists before "+N daha".
pub const CELL_ENTRIES: usize = 3;

/// Opens an item of a kind (`task`, `routine`, `goal`) over its own screen.
pub type Open = Rc<dyn Fn(Uuid, &str)>;

/// What the screen needs from the app.
pub struct Surroundings {
    pub store: Store,
    pub localization: Localization,
    /// The tag filter the strip turns on (`E6`).
    pub filter: TagFilter,
    pub open: Open,
    pub clock: Arc<dyn Clock>,
}

/// Fills `CalendarPage` and answers it. Clones share the same state.
pub struct CalendarPanel<W: ComponentHandle + 'static> {
    inner: Rc<Inner<W>>,
}

impl<W: ComponentHandle + 'static> Clone for CalendarPanel<W> {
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
    view: View,
    /// The day the view is around; today until the user moves.
    anchor: Option<NaiveDate>,
    calendar: Option<Arc<Calendar>>,
    loading: bool,
    failed: bool,
    /// What `open` and `open-day` are given an index into.
    opens: Vec<(Uuid, String)>,
    days: Vec<NaiveDate>,
    reading: Option<JoinHandle<()>>,
    filtering: Option<JoinHandle<()>>,
}

impl<W> CalendarPanel<W>
where
    W: ComponentHandle + 'static,
    for<'a> CalendarPage<'a>: Global<'a, W>,
{
    /// Connects `CalendarPage` in `window`.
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
        let model = window.global::<CalendarPage<'_>>();
        let on = with.clone();
        model.on_view_chosen(move |index| on(&|panel| panel.choose(index)));
        let on = with.clone();
        model.on_previous(move || on(&|panel| panel.step(-1)));
        let on = with.clone();
        model.on_next(move || on(&|panel| panel.step(1)));
        let on = with.clone();
        model.on_go_today(move || on(&|panel| panel.go_today()));
        let on = with.clone();
        model.on_open(move |index| on(&|panel| panel.open(index)));
        let on = with.clone();
        model.on_open_day(move |index| on(&|panel| panel.open_day(index)));
        model.on_retry(move || with(&|panel| panel.read()));
        panel.show();
        panel
    }

    /// Starts on today's month for whoever is signed in, and follows the tag filter.
    pub fn follow(&self) {
        {
            let mut state = self.inner.state.borrow_mut();
            state.view = View::default();
            state.anchor = None;
            if let Some(handle) = state.filtering.take() {
                handle.abort();
            }
        }
        let mut filter = self.inner.around.filter.subscribe();
        let weak = Rc::downgrade(&self.inner);
        let filtering = slint::spawn_local(async move {
            while filter.changed().await.is_ok() {
                let Some(inner) = weak.upgrade() else {
                    return;
                };
                Self { inner }.show();
            }
        })
        .ok();
        self.inner.state.borrow_mut().filtering = filtering;
        self.read();
    }

    fn today(&self) -> NaiveDate {
        calendar::today_in(self.inner.around.clock.now(), &Local)
    }

    fn anchor(&self) -> NaiveDate {
        let anchor = self.inner.state.borrow().anchor;
        anchor.unwrap_or_else(|| self.today())
    }

    /// Reads the range the view shows.
    fn read(&self) {
        let anchor = self.anchor();
        let (from, to) = {
            let mut state = self.inner.state.borrow_mut();
            state.anchor = Some(anchor);
            if let Some(handle) = state.reading.take() {
                handle.abort();
            }
            state.calendar = None;
            state.loading = true;
            state.failed = false;
            calendar::range(state.view, anchor)
        };
        let mut observer = self
            .inner
            .around
            .store
            .observe(&calendar::calendar(from, to));
        let weak = Rc::downgrade(&self.inner);
        let reading = slint::spawn_local(async move {
            loop {
                let Some(inner) = weak.upgrade() else {
                    return;
                };
                Self { inner }.answered(observer.snapshot());
                if !observer.changed().await {
                    return;
                }
            }
        });
        match reading {
            Ok(handle) => self.inner.state.borrow_mut().reading = Some(handle),
            Err(error) => tracing::error!(%error, "the calendar cannot be followed"),
        }
        self.show();
    }

    fn answered(&self, snapshot: Snapshot<Calendar>) {
        {
            let mut state = self.inner.state.borrow_mut();
            state.loading = matches!(snapshot.status, Status::Loading);
            state.failed = matches!(snapshot.status, Status::Failed(_)) && snapshot.data.is_none();
            if snapshot.data.is_some() {
                state.calendar = snapshot.data;
            }
        }
        self.show();
    }

    fn choose(&self, index: i32) {
        let Some(view) = View::at(index) else {
            return;
        };
        self.inner.state.borrow_mut().view = view;
        self.read();
    }

    fn step(&self, by: i32) {
        let anchor = self.anchor();
        {
            let mut state = self.inner.state.borrow_mut();
            state.anchor = Some(calendar::shift(state.view, anchor, by));
        }
        self.read();
    }

    fn go_today(&self) {
        self.inner.state.borrow_mut().anchor = Some(self.today());
        self.read();
    }

    fn open(&self, index: i32) {
        let id = {
            let state = self.inner.state.borrow();
            usize::try_from(index)
                .ok()
                .and_then(|index| state.opens.get(index).cloned())
        };
        if let Some((id, kind)) = id {
            (self.inner.around.open)(id, &kind);
        }
    }

    /// A day of the week or the month opens in the day view.
    fn open_day(&self, index: i32) {
        let day = {
            let state = self.inner.state.borrow();
            usize::try_from(index)
                .ok()
                .and_then(|index| state.days.get(index).copied())
        };
        let Some(day) = day else {
            return;
        };
        {
            let mut state = self.inner.state.borrow_mut();
            state.view = View::Day;
            state.anchor = Some(day);
        }
        self.read();
    }

    fn show(&self) {
        let Some(window) = self.inner.window.upgrade() else {
            return;
        };
        let language = self.inner.around.localization.current().language;
        let today = self.today();
        let filter = self.inner.around.filter.current();
        let mut state = self.inner.state.borrow_mut();
        let anchor = state.anchor.unwrap_or(today);
        let view = state.view;
        let (from, to) = calendar::range(view, anchor);
        let narrowed = state
            .calendar
            .as_deref()
            .filter(|calendar| calendar.from == from && calendar.to == to)
            .map(|calendar| calendar::narrowed(calendar, &filter));
        let mut opens = Vec::new();
        let mut row = |entry_id: Uuid, kind: &str, title: &str, label: &str, done: bool| {
            opens.push((entry_id, kind.to_owned()));
            CalendarEntryRow {
                index: whole(opens.len() - 1),
                title: title.into(),
                kind: kind.into(),
                label: label.into(),
                done,
            }
        };
        let mut days = Vec::new();
        let mut rows = Vec::new();
        let mut running = Vec::new();
        if let Some(calendar) = &narrowed {
            let by_day = calendar::entries_by_day(calendar, from, to);
            for (index, (day, entries)) in by_day.iter().enumerate() {
                let cut = if view == View::Month {
                    entries.len().min(CELL_ENTRIES)
                } else {
                    entries.len()
                };
                let shown: Vec<CalendarEntryRow> = entries[..cut]
                    .iter()
                    .map(|entry: &Entry| {
                        row(
                            entry.id,
                            entry.kind.of(),
                            &entry.title,
                            entry_label(entry.kind, language),
                            entry.done,
                        )
                    })
                    .collect();
                let left = entries.len() - cut;
                let heading = heading(*day, language);
                rows.push(CalendarDayRow {
                    index: whole(index),
                    number: day.format("%-d").to_string().into(),
                    label: language
                        .count(
                            key!("calendar.cell"),
                            i64::try_from(entries.len()).unwrap_or(i64::MAX),
                            &[("day", &heading)],
                        )
                        .into(),
                    heading: heading.into(),
                    today: *day == today,
                    outside: view == View::Month && !same_month(*day, anchor),
                    entries: ModelRc::new(VecModel::from(shown)),
                    more: if left == 0 {
                        String::new()
                    } else {
                        language.count(
                            key!("calendar.more"),
                            i64::try_from(left).unwrap_or(i64::MAX),
                            &[],
                        )
                    }
                    .into(),
                });
                days.push(*day);
            }
            let through = if view == View::Day {
                calendar::running_on(calendar, anchor)
            } else {
                calendar::running_through(calendar, from, to)
            };
            running = through
                .iter()
                .map(|running: &Running| {
                    row(
                        running.id,
                        &running.item_kind,
                        &running.title,
                        running_label(&running.item_kind, language),
                        running.done,
                    )
                })
                .collect();
        }
        state.opens = opens;
        state.days = days;
        let model = window.global::<CalendarPage<'_>>();
        model.set_view(view.index());
        model.set_title(title(view, anchor, from, to, language).into());
        model.set_views(ModelRc::new(VecModel::from(
            [
                key!("calendar.views.day"),
                key!("calendar.views.week"),
                key!("calendar.views.month"),
            ]
            .map(|key| TabItem {
                text: language.text(key).into(),
                ..TabItem::default()
            })
            .to_vec(),
        )));
        model.set_weekdays(ModelRc::new(VecModel::from(
            language
                .weekdays_from_monday()
                .map(slint::SharedString::from)
                .to_vec(),
        )));
        model.set_days(ModelRc::new(VecModel::from(rows)));
        model.set_running(ModelRc::new(VecModel::from(running)));
        model.set_loading(state.loading);
        model.set_failed(state.failed);
    }
}

fn whole(number: usize) -> i32 {
    i32::try_from(number).unwrap_or(i32::MAX)
}

fn same_month(day: NaiveDate, anchor: NaiveDate) -> bool {
    day.format("%Y-%m").to_string() == anchor.format("%Y-%m").to_string()
}

/// "17 Aralık Perşembe".
fn heading(day: NaiveDate, language: Language) -> String {
    language.day_in_words(
        day,
        DayStyle {
            weekday: Some(Width::Long),
            month: Width::Long,
            year: false,
        },
    )
}

/// "Aralık 2026", "14 Ara – 20 Ara 2026", "17 Aralık 2026 Perşembe".
fn title(
    view: View,
    anchor: NaiveDate,
    from: NaiveDate,
    to: NaiveDate,
    language: Language,
) -> String {
    match view {
        View::Month => language.month_and_year(anchor),
        View::Week => {
            let short = |day, year| {
                language.day_in_words(
                    day,
                    DayStyle {
                        weekday: None,
                        month: Width::Short,
                        year,
                    },
                )
            };
            format!("{} – {}", short(from, false), short(to, true))
        }
        View::Day => language.day_in_words(
            anchor,
            DayStyle {
                weekday: Some(Width::Long),
                month: Width::Long,
                year: true,
            },
        ),
    }
}

fn entry_label(kind: EntryKind, language: Language) -> &'static str {
    language.text(match kind {
        EntryKind::TaskDue => key!("calendar.kinds.taskDue"),
        EntryKind::TaskOn => key!("calendar.kinds.taskOn"),
        EntryKind::TaskStart => key!("calendar.kinds.taskStart"),
        EntryKind::Routine => key!("calendar.kinds.routine"),
        EntryKind::GoalStart => key!("calendar.kinds.goalStart"),
        EntryKind::GoalEnd => key!("calendar.kinds.goalEnd"),
    })
}

fn running_label(kind: &str, language: Language) -> &'static str {
    language.text(if kind == "goal" {
        key!("calendar.runningKinds.goal")
    } else {
        key!("calendar.runningKinds.task")
    })
}
