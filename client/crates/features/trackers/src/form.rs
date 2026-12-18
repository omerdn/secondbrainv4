//! The new tracker form (T8.5.7, PRD `K1`, `K5`, `T1`, `UX2`): `ui/slint/features/trackers/
//! tracker-form.slint`. One screen: a preset, then the sentence. What is checked and sent is
//! [`client_core::tracker::form`]; the target is a decimal and never a float.
//!
//! Problems are said next to their field once "Oluştur" was pressed, and go as they are fixed. The
//! tracker is created, then tagged; a tag that fails leaves it. Then it opens in the detail.

use std::cell::RefCell;
use std::rc::Rc;

use chrono::{Datelike, NaiveDate};
use client_core::api::{ApiError, Change, Submission};
use client_core::contracts::items::Tag;
use client_core::contracts::tracking::{Aggregation, Direction, TrackerView};
use client_core::creation;
use client_core::i18n::{Key, Language, Localization};
use client_core::key;
use client_core::state::{Mutation, Store, Topic};
use client_core::tags;
use client_core::tracker::form::{Draft, Field, Problem};
use client_core::tracker::{PeriodKind, Preset};
use client_ui::trackers::{Choice, Day, NewTracker};
use slint::{ComponentHandle, Global, ModelRc, SharedString, VecModel, Weak};
use uuid::Uuid;

use crate::{whole, words};

/// What the form needs from the app.
pub struct FormSurroundings {
    pub store: Store,
    pub localization: Localization,
    /// Opens the new tracker in the detail panel.
    pub open: Rc<dyn Fn(Uuid)>,
}

/// Fills `NewTracker` and answers it. Clones share the same state.
pub struct TrackerFormPanel<W: ComponentHandle + 'static> {
    inner: Rc<Inner<W>>,
}

impl<W: ComponentHandle + 'static> Clone for TrackerFormPanel<W> {
    fn clone(&self) -> Self {
        Self {
            inner: Rc::clone(&self.inner),
        }
    }
}

struct Inner<W: ComponentHandle + 'static> {
    window: Weak<W>,
    around: FormSurroundings,
    state: RefCell<State>,
}

#[derive(Default)]
struct State {
    draft: Draft,
    /// Said once "Oluştur" was pressed.
    problems: Vec<(Field, Problem)>,
    checked: bool,
    tags: Vec<(Tag, bool)>,
    busy: bool,
    failed: bool,
    submission: Submission,
}

impl<W> TrackerFormPanel<W>
where
    W: ComponentHandle + 'static,
    for<'a> NewTracker<'a>: Global<'a, W>,
{
    /// Connects `NewTracker` in `window`.
    pub fn attach(window: &W, around: FormSurroundings) -> Self {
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
        let model = window.global::<NewTracker<'_>>();
        let on = with.clone();
        model.on_begin(move || on(&|panel| panel.begin()));
        let on = with.clone();
        model.on_edited(move |title, description, unit, target| {
            on(&|panel| {
                panel.edit(|draft| {
                    title.as_str().clone_into(&mut draft.title);
                    description.as_str().clone_into(&mut draft.description);
                    unit.as_str().clone_into(&mut draft.unit);
                    target.as_str().clone_into(&mut draft.target);
                });
            });
        });
        let on = with.clone();
        model.on_preset_chosen(move |index| {
            on(&|panel| {
                let Some(preset) = usize::try_from(index).ok().and_then(Preset::at) else {
                    return;
                };
                let count = panel.language().text(key!("trackers.countUnit"));
                panel.edit(|draft| draft.choose(preset, count));
                let unit = panel.inner.state.borrow().draft.unit.clone();
                if let Some(window) = panel.inner.window.upgrade() {
                    window.global::<NewTracker<'_>>().set_unit(unit.into());
                }
            });
        });
        let on = with.clone();
        model.on_period_chosen(move |index| {
            on(&|panel| {
                if let Some(kind) = usize::try_from(index).ok().and_then(PeriodKind::at) {
                    panel.edit(|draft| draft.period = kind);
                }
            });
        });
        let on = with.clone();
        model.on_dates_edited(move |start, end| {
            on(&|panel| {
                panel.edit(|draft| {
                    draft.start = date_of(&start);
                    draft.end = date_of(&end);
                });
            });
        });
        let on = with.clone();
        model.on_direction_chosen(move |index| {
            on(&|panel| {
                if let Some(direction) = usize::try_from(index)
                    .ok()
                    .and_then(|index| Direction::ALL.get(index).copied())
                {
                    panel.edit(|draft| draft.direction = direction);
                }
            });
        });
        let on = with.clone();
        model.on_aggregation_chosen(move |index| {
            on(&|panel| {
                if let Some(aggregation) = usize::try_from(index)
                    .ok()
                    .and_then(|index| Aggregation::ALL.get(index).copied())
                {
                    panel.edit(|draft| draft.aggregation = aggregation);
                }
            });
        });
        let on = with.clone();
        model.on_tag_toggled(move |index, chosen| {
            on(&|panel| {
                if let Ok(index) = usize::try_from(index)
                    && let Some(tag) = panel.inner.state.borrow_mut().tags.get_mut(index)
                {
                    tag.1 = chosen;
                }
                panel.show();
            });
        });
        model.on_create(move || with(&|panel| panel.create()));
        panel
    }

    fn language(&self) -> Language {
        self.inner.around.localization.current().language
    }

    /// The window opened: an empty form with the preset it was opened with, and the user's tags.
    fn begin(&self) {
        let Some(window) = self.inner.window.upgrade() else {
            return;
        };
        let model = window.global::<NewTracker<'_>>();
        let preset = usize::try_from(model.get_preset())
            .ok()
            .and_then(Preset::at);
        {
            let mut state = self.inner.state.borrow_mut();
            let tags = std::mem::take(&mut state.tags);
            *state = State {
                tags: tags.into_iter().map(|(tag, _)| (tag, false)).collect(),
                ..State::default()
            };
            if let Some(preset) = preset {
                let count = self.language().text(key!("trackers.countUnit"));
                state.draft.choose(preset, count);
            }
        }
        {
            // Typed text is the field's own; it is written only when the form starts.
            let state = self.inner.state.borrow();
            let draft = &state.draft;
            model.set_title(draft.title.as_str().into());
            model.set_description(draft.description.as_str().into());
            model.set_unit(draft.unit.as_str().into());
            model.set_target(draft.target.as_str().into());
        }
        model.set_advanced(false);
        self.show();
        let store = self.inner.around.store.clone();
        let weak = Rc::downgrade(&self.inner);
        let started = slint::spawn_local(async move {
            let own = creation::once(&store, &tags::tags()).await;
            let (Some(own), Some(inner)) = (own, weak.upgrade()) else {
                return;
            };
            inner.state.borrow_mut().tags = own.iter().cloned().map(|tag| (tag, false)).collect();
            Self { inner }.show();
        });
        if let Err(error) = started {
            tracing::error!(%error, "the tags cannot be read");
        }
    }

    fn edit(&self, change: impl FnOnce(&mut Draft)) {
        {
            let mut state = self.inner.state.borrow_mut();
            change(&mut state.draft);
            // A problem said stays only while it is still there.
            if state.checked {
                state.problems = state.draft.check();
            }
        }
        self.show();
    }

    /// Creates the tracker, then tags it, then opens it.
    fn create(&self) {
        let (request, tags, mut submission) = {
            let mut state = self.inner.state.borrow_mut();
            if state.busy {
                return;
            }
            state.checked = true;
            state.problems = state.draft.check();
            let Some(request) = state.draft.request() else {
                drop(state);
                self.show();
                return;
            };
            state.busy = true;
            state.failed = false;
            let tags: Vec<Uuid> = state
                .tags
                .iter()
                .filter(|(_, chosen)| *chosen)
                .map(|(tag, _)| tag.id)
                .collect();
            (request, tags, std::mem::take(&mut state.submission))
        };
        self.show();
        let store = self.inner.around.store.clone();
        let weak = Rc::downgrade(&self.inner);
        let started = slint::spawn_local(async move {
            let mutation = Mutation::new(Change::post("/trackers").json(&request))
                .affects([Topic::kind("tracker"), Topic::Items]);
            let answer: Result<TrackerView, ApiError> =
                store.submit(&mut submission, mutation).await;
            let Some(inner) = weak.upgrade() else {
                return;
            };
            let panel = Self { inner };
            let id = match answer {
                Ok(tracker) => tracker.item.id,
                Err(error) => {
                    tracing::warn!(area = "trackers", code = ?error.failure, "creating a tracker failed");
                    let mut state = panel.inner.state.borrow_mut();
                    state.busy = false;
                    state.failed = true;
                    state.submission = submission;
                    drop(state);
                    panel.show();
                    return;
                }
            };
            if let Err(error) = creation::tag(&store, id, tags).await {
                tracing::warn!(area = "trackers", code = ?error.failure, "tagging a tracker failed");
            }
            {
                let mut state = panel.inner.state.borrow_mut();
                state.busy = false;
                state.submission = Submission::default();
            }
            if let Some(window) = panel.inner.window.upgrade() {
                window.global::<NewTracker<'_>>().set_open(false);
            }
            (panel.inner.around.open)(id);
            panel.show();
        });
        if let Err(error) = started {
            tracing::error!(%error, "a tracker cannot be created");
        }
    }

    // ---- Drawing ----

    fn show(&self) {
        let Some(window) = self.inner.window.upgrade() else {
            return;
        };
        let locale = self.inner.around.localization.current();
        let language = locale.language;
        let state = self.inner.state.borrow();
        let draft = &state.draft;
        let model = window.global::<NewTracker<'_>>();
        let error = |field: Field| -> SharedString {
            state
                .problems
                .iter()
                .find(|(of, _)| *of == field)
                .map(|(_, problem)| language.text(problem_text(*problem)))
                .unwrap_or_default()
                .into()
        };
        model.set_title_error(error(Field::Title));
        model.set_unit_error(error(Field::Unit));
        model.set_target_error(error(Field::Target));
        model.set_start_error(error(Field::RangeStart));
        model.set_end_error(error(Field::RangeEnd));
        model.set_start(day_of(draft.start));
        model.set_end(day_of(draft.end));
        let preset = draft.preset();
        model.set_preset(preset.map_or(-1, |preset| whole(preset.index())));
        let names: Vec<SharedString> = Preset::ALL
            .iter()
            .map(|preset| language.text(words::preset_name(*preset)).into())
            .collect();
        model.set_presets(ModelRc::new(VecModel::from(names)));
        model.set_preset_hint(
            preset
                .map(|preset| language.text(words::preset_hint(preset)))
                .unwrap_or_default()
                .into(),
        );
        model.set_periods(choices(
            PeriodKind::ALL.iter().map(|kind| words::period_key(*kind)),
            language,
        ));
        model.set_period(whole(draft.period.index()));
        model.set_compare(words::compare(draft.direction, language).into());
        let period = words::period_phrase(draft.period, draft.period(), locale);
        model.set_sentence(
            words::sentence(
                &period,
                draft.direction,
                draft.aggregation,
                &draft.target,
                &draft.unit,
                language,
            )
            .into(),
        );
        model.set_directions(choices(
            Direction::ALL
                .iter()
                .map(|direction| words::direction_name(*direction)),
            language,
        ));
        model.set_direction(position(Direction::ALL, draft.direction));
        model.set_aggregations(choices(
            Aggregation::ALL
                .iter()
                .map(|aggregation| words::aggregation_name(*aggregation)),
            language,
        ));
        model.set_aggregation(position(Aggregation::ALL, draft.aggregation));
        let tags: Vec<Choice> = state
            .tags
            .iter()
            .map(|(tag, chosen)| Choice {
                text: tag.name.as_str().into(),
                chosen: *chosen,
                ..Choice::default()
            })
            .collect();
        model.set_tags(ModelRc::new(VecModel::from(tags)));
        model.set_busy(state.busy);
        model.set_failed(state.failed);
    }
}

fn choices(keys: impl Iterator<Item = Key>, language: Language) -> ModelRc<Choice> {
    let choices: Vec<Choice> = keys
        .map(|key| Choice {
            text: language.text(key).into(),
            ..Choice::default()
        })
        .collect();
    ModelRc::new(VecModel::from(choices))
}

fn position<T: PartialEq>(all: &[T], value: T) -> i32 {
    all.iter().position(|one| *one == value).map_or(-1, whole)
}

fn problem_text(problem: Problem) -> Key {
    match problem {
        Problem::Required => key!("trackers.errors.required"),
        Problem::InvalidNumber => key!("trackers.errors.invalidNumber"),
        Problem::Positive => key!("trackers.errors.positive"),
        Problem::InvalidDay => key!("trackers.errors.invalidDay"),
        Problem::EndBeforeStart => key!("trackers.errors.endBeforeStart"),
    }
}

fn date_of(day: &Day) -> Option<NaiveDate> {
    let part = |value| u32::try_from(value).ok();
    NaiveDate::from_ymd_opt(day.year, part(day.month)?, part(day.day)?).filter(|_| day.year > 0)
}

fn day_of(date: Option<NaiveDate>) -> Day {
    let part = |value: u32| i32::try_from(value).unwrap_or_default();
    date.map_or_else(Day::default, |date| Day {
        year: date.year(),
        month: part(date.month()),
        day: part(date.day()),
    })
}
