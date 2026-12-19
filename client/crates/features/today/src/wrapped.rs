//! Wrapped cards under the day (T8.7.9, PRD `OZ2`–`OZ6`): the finished week, month and year, each
//! shown through the next period, with an image made on the device. The rules are in
//! [`client_core::wrapped`]; drawing and handing on the image belong to the app.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use client_core::contracts::wrapped::Wrapped;
use client_core::i18n::Localization;
use client_core::key;
use client_core::state::Store;
use client_core::wrapped::{self, PERIODS};
use client_ui::today::{WrappedCard, WrappedCards, WrappedStat};
use slint::{ComponentHandle, Global, JoinHandle, ModelRc, SharedString, VecModel, Weak};

/// What became of an image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// Saved on the desktop, under this file name.
    Saved(String),
    /// The phone's share screen opened.
    Opened,
    /// Not possible on this system version.
    Unsupported,
    Failed,
}

/// Draws the SVG of an image named so (without extension) and hands it on, then answers on the
/// interface thread.
pub type Share = Rc<dyn Fn(String, String, Box<dyn FnOnce(Outcome)>)>;

/// What the cards need from the app.
pub struct WrappedSurroundings {
    pub store: Store,
    pub localization: Localization,
    pub share: Share,
    /// The desktop saves the image; a phone shares it.
    pub saves: bool,
}

/// Fills `WrappedCards`. Clones share the same state.
pub struct WrappedPanel<W: ComponentHandle + 'static> {
    inner: Rc<Inner<W>>,
}

impl<W: ComponentHandle + 'static> Clone for WrappedPanel<W> {
    fn clone(&self) -> Self {
        Self {
            inner: Rc::clone(&self.inner),
        }
    }
}

struct Inner<W: ComponentHandle + 'static> {
    window: Weak<W>,
    around: WrappedSurroundings,
    state: RefCell<State>,
}

#[derive(Default)]
struct Card {
    wrapped: Option<Arc<Wrapped>>,
    busy: bool,
    outcome: Option<Outcome>,
}

#[derive(Default)]
struct State {
    cards: [Card; 3],
    readings: Vec<JoinHandle<()>>,
}

impl<W> WrappedPanel<W>
where
    W: ComponentHandle + 'static,
    for<'a> WrappedCards<'a>: Global<'a, W>,
{
    /// Connects `WrappedCards` in `window`.
    pub fn attach(window: &W, around: WrappedSurroundings) -> Self {
        let panel = Self {
            inner: Rc::new(Inner {
                window: window.as_weak(),
                around,
                state: RefCell::default(),
            }),
        };
        let model = window.global::<WrappedCards<'_>>();
        model.set_saves(panel.inner.around.saves);
        let weak = Rc::downgrade(&panel.inner);
        model.on_share(move |index| {
            if let Some(inner) = weak.upgrade() {
                Self { inner }.share(index);
            }
        });
        panel
    }

    /// Reads the three periods for whoever signed in. An idle period, an error or a wait shows no
    /// card.
    pub fn follow(&self) {
        {
            let mut state = self.inner.state.borrow_mut();
            for handle in state.readings.drain(..) {
                handle.abort();
            }
            state.cards = Default::default();
        }
        for (place, period) in PERIODS.into_iter().enumerate() {
            let mut observer = self.inner.around.store.observe(&wrapped::wrapped(period));
            let weak = Rc::downgrade(&self.inner);
            let reading = slint::spawn_local(async move {
                loop {
                    let Some(inner) = weak.upgrade() else {
                        return;
                    };
                    let panel = Self { inner };
                    if let Some(data) = observer.snapshot().data {
                        panel.inner.state.borrow_mut().cards[place].wrapped = Some(data);
                        panel.show();
                    }
                    drop(panel);
                    if !observer.changed().await {
                        return;
                    }
                }
            });
            match reading {
                Ok(handle) => self.inner.state.borrow_mut().readings.push(handle),
                Err(error) => tracing::error!(%error, "Wrapped cannot be followed"),
            }
        }
        self.show();
    }

    /// The shown cards, in order: indexes of `state.cards`.
    fn shown(state: &State) -> Vec<usize> {
        (0..state.cards.len())
            .filter(|&place| {
                state.cards[place]
                    .wrapped
                    .as_ref()
                    .is_some_and(|wrapped| !wrapped.empty)
            })
            .collect()
    }

    fn share(&self, index: i32) {
        let language = self.inner.around.localization.current().language;
        let (place, card) = {
            let mut state = self.inner.state.borrow_mut();
            let shown = Self::shown(&state);
            let Some(place) = usize::try_from(index)
                .ok()
                .and_then(|index| shown.get(index).copied())
            else {
                return;
            };
            let entry = &mut state.cards[place];
            let Some(wrapped) = entry.wrapped.clone() else {
                return;
            };
            if entry.busy {
                return;
            }
            entry.busy = true;
            entry.outcome = None;
            (place, wrapped::card(&wrapped, language))
        };
        self.show();
        let weak = Rc::downgrade(&self.inner);
        (self.inner.around.share)(
            wrapped::svg(&card),
            card.name,
            Box::new(move |outcome| {
                let Some(inner) = weak.upgrade() else {
                    return;
                };
                {
                    let mut state = inner.state.borrow_mut();
                    state.cards[place].busy = false;
                    state.cards[place].outcome = Some(outcome);
                }
                Self { inner }.show();
            }),
        );
    }

    fn show(&self) {
        let language = self.inner.around.localization.current().language;
        let cards: Vec<WrappedCard> = {
            let state = self.inner.state.borrow();
            Self::shown(&state)
                .into_iter()
                .map(|place| {
                    let card = &state.cards[place];
                    let Some(shown) = card.wrapped.as_deref() else {
                        return WrappedCard::default();
                    };
                    let stats: Vec<WrappedStat> = wrapped::stats(shown, language)
                        .into_iter()
                        .map(|stat| WrappedStat {
                            value: stat.value.into(),
                            label: stat.label.into(),
                        })
                        .collect();
                    let lines: Vec<SharedString> = wrapped::lines(shown, language, false)
                        .into_iter()
                        .map(Into::into)
                        .collect();
                    let (outcome, failed) = match &card.outcome {
                        None | Some(Outcome::Opened) => (String::new(), false),
                        Some(Outcome::Saved(file)) => (
                            language.fill(key!("wrapped.saved"), &[("file", file)]),
                            false,
                        ),
                        Some(Outcome::Unsupported) => {
                            (language.text(key!("wrapped.unsupported")).to_owned(), true)
                        }
                        Some(Outcome::Failed) => {
                            (language.text(key!("wrapped.shareFailed")).to_owned(), true)
                        }
                    };
                    WrappedCard {
                        title: wrapped::title(shown, language, false).into(),
                        range: wrapped::range(shown, language).into(),
                        stats: ModelRc::new(VecModel::from(stats)),
                        lines: ModelRc::new(VecModel::from(lines)),
                        busy: card.busy,
                        outcome: outcome.into(),
                        failed,
                    }
                })
                .collect()
        };
        if let Some(window) = self.inner.window.upgrade() {
            window
                .global::<WrappedCards<'_>>()
                .set_cards(ModelRc::new(VecModel::from(cards)));
        }
    }
}
