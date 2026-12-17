//! Asking for what a completion writes to the linked trackers (PRD `R14`, T8.5.4). Before a +1 the
//! routine's trackers are read; without any, it is completed at once. Otherwise each tracker gets
//! a field with the user's last value in it: "Kaydet" sends the amounts, "Kaydetme" completes
//! without them, and closing the window completes nothing. The window is
//! `ui/slint/features/routines/amounts.slint`.

use std::cell::RefCell;
use std::rc::Rc;

use client_core::contracts::routines::{LinkedTracker, TrackerAmount};
use client_core::creation::once;
use client_core::i18n::Localization;
use client_core::key;
use client_core::routine::turns;
use client_core::state::Store;
use client_ui::routines::{AmountRow, RoutineAmounts};
use slint::{ComponentHandle, Global, ModelRc, VecModel, Weak};
use uuid::Uuid;

/// What is done with the answer: the amounts to send, or `None` when the window was closed.
pub type Answer = Box<dyn FnOnce(Option<Vec<TrackerAmount>>)>;

/// Asks for the amounts of a +1 on a routine, then answers.
pub type Ask = Rc<dyn Fn(Uuid, Answer)>;

/// Asks for the amounts of one +1 at a time. Clones share the same window.
pub struct AmountsPrompt<W: ComponentHandle + 'static> {
    inner: Rc<Inner<W>>,
}

impl<W: ComponentHandle + 'static> Clone for AmountsPrompt<W> {
    fn clone(&self) -> Self {
        Self {
            inner: Rc::clone(&self.inner),
        }
    }
}

struct Inner<W: ComponentHandle + 'static> {
    window: Weak<W>,
    store: Store,
    localization: Localization,
    state: RefCell<State>,
}

#[derive(Default)]
struct State {
    /// The trackers asked about and what is typed for each.
    rows: Vec<(LinkedTracker, String, bool)>,
    answer: Option<Answer>,
}

impl<W> AmountsPrompt<W>
where
    W: ComponentHandle + 'static,
    for<'a> RoutineAmounts<'a>: Global<'a, W>,
{
    /// Connects `RoutineAmounts` in `window`.
    pub fn attach(window: &W, store: Store, localization: Localization) -> Self {
        let prompt = Self {
            inner: Rc::new(Inner {
                window: window.as_weak(),
                store,
                localization,
                state: RefCell::default(),
            }),
        };
        let weak = Rc::downgrade(&prompt.inner);
        let with = move |run: &dyn Fn(Self)| {
            if let Some(inner) = weak.upgrade() {
                run(Self { inner });
            }
        };
        let model = window.global::<RoutineAmounts<'_>>();
        let on = with.clone();
        model.on_edited(move |index, text| on(&|prompt| prompt.edited(index, &text)));
        let on = with.clone();
        model.on_save(move || on(&|prompt| prompt.save()));
        let on = with.clone();
        model.on_skip(move || on(&|prompt| prompt.answer(Some(Vec::new()))));
        model.on_dismissed(move || with(&|prompt| prompt.answer(None)));
        prompt
    }

    /// What the Rutinler screen (`in_detail` false) or the detail panel asks with.
    pub fn asker(&self, in_detail: bool) -> Ask {
        let prompt = self.clone();
        Rc::new(move |routine, answer| prompt.ask(routine, in_detail, answer))
    }

    /// Asks before `routine` gets its +1, then gives `answer` what to send. `in_detail` says where
    /// the window opens.
    fn ask(&self, routine: Uuid, in_detail: bool, answer: Answer) {
        let store = self.inner.store.clone();
        let weak = Rc::downgrade(&self.inner);
        let started = slint::spawn_local(async move {
            // Unreadable trackers are none: the completion is not held up for them.
            let linked = once(&store, &turns::linked(routine)).await;
            let Some(inner) = weak.upgrade() else {
                return;
            };
            let prompt = Self { inner };
            match linked.filter(|linked| !linked.is_empty()) {
                None => answer(Some(Vec::new())),
                Some(linked) => {
                    let language = prompt.inner.localization.current().language;
                    {
                        let mut state = prompt.inner.state.borrow_mut();
                        // A window still open for another +1 closes as if it were dismissed.
                        if let Some(earlier) = state.answer.take() {
                            earlier(None);
                        }
                        state.rows = linked
                            .iter()
                            .map(|tracker| {
                                let last = tracker
                                    .last_value
                                    .map(|value| language.amount(&value.to_string()))
                                    .unwrap_or_default();
                                (tracker.clone(), last, false)
                            })
                            .collect();
                        state.answer = Some(answer);
                    }
                    prompt.show();
                    if let Some(window) = prompt.inner.window.upgrade() {
                        let model = window.global::<RoutineAmounts<'_>>();
                        model.set_in_detail(in_detail);
                        model.set_open(true);
                    }
                }
            }
        });
        if let Err(error) = started {
            tracing::error!(%error, "the linked trackers cannot be read");
        }
    }

    fn edited(&self, index: i32, text: &str) {
        if let Ok(index) = usize::try_from(index)
            && let Some(row) = self.inner.state.borrow_mut().rows.get_mut(index)
        {
            // Not drawn again: the field keeps what is typed.
            row.1 = text.to_owned();
            row.2 = false;
        }
    }

    fn save(&self) {
        let typed: Vec<(Uuid, String)> = self
            .inner
            .state
            .borrow()
            .rows
            .iter()
            .map(|(tracker, text, _)| (tracker.item.id, text.clone()))
            .collect();
        match turns::amounts(&typed) {
            Ok(amounts) => self.answer(Some(amounts)),
            Err(wrong) => {
                for (index, row) in self.inner.state.borrow_mut().rows.iter_mut().enumerate() {
                    row.2 = wrong.contains(&index);
                }
                self.show();
            }
        }
    }

    fn answer(&self, amounts: Option<Vec<TrackerAmount>>) {
        let answer = {
            let mut state = self.inner.state.borrow_mut();
            state.rows.clear();
            state.answer.take()
        };
        if let Some(window) = self.inner.window.upgrade() {
            window.global::<RoutineAmounts<'_>>().set_open(false);
        }
        if let Some(answer) = answer {
            answer(amounts);
        }
    }

    fn show(&self) {
        let Some(window) = self.inner.window.upgrade() else {
            return;
        };
        let language = self.inner.localization.current().language;
        let rows: Vec<AmountRow> = self
            .inner
            .state
            .borrow()
            .rows
            .iter()
            .map(|(tracker, text, invalid)| AmountRow {
                label: language
                    .fill(
                        key!("routines.amounts.field"),
                        &[("title", &tracker.item.title), ("unit", &tracker.unit)],
                    )
                    .into(),
                text: text.as_str().into(),
                invalid: *invalid,
            })
            .collect();
        window
            .global::<RoutineAmounts<'_>>()
            .set_rows(ModelRc::new(VecModel::from(rows)));
    }
}
