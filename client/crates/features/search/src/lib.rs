//! Search, the command palette and the keyboard shortcuts (T8.4.9, PRD `AR1`, `AR2`). The window
//! is in `ui/slint/features/search`.
//!
//! - What is typed is searched on the server a moment after the typing stops; the server answers
//!   only with what the user sees (`AR2`). Commands are matched here.
//! - Tags whose name matches are suggested above the results, only tags after `#`; a chosen one is
//!   added to the strip's filter and shown in the box, where it can be taken off again (`E6`). It
//!   does not change what is found (`AR1`).
//! - A key press the page did not use comes here; [`client_core::shortcuts`] says what it means.
//!
//! Everything runs on the interface thread; the [`Store`] does the waiting.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use client_core::api::Platform;
use client_core::contracts::items::Item;
use client_core::contracts::search::{SearchField, SearchHit};
use client_core::i18n::{Language, Localization};
use client_core::key;
use client_core::search::{self, Command, LONGEST, Mode};
use client_core::shortcuts::{self, Press, Shortcut};
use client_core::state::{Status, Store};
use client_core::tags::{Shown, Toggled};
use client_ui::search::{CommandRow, FoundRow, Search, SearchState, TagChoice};
use slint::{Color, ComponentHandle, Global, JoinHandle, ModelRc, Timer, VecModel, Weak};
use uuid::Uuid;

/// The wait after the last key before searching.
pub const PAUSE: Duration = Duration::from_millis(250);

/// What the palette needs from the app.
pub struct Surroundings {
    pub store: Store,
    pub localization: Localization,
    pub platform: Platform,
    /// Opens an object that was found: its screen, then its detail.
    pub open: Rc<dyn Fn(&Item)>,
    /// Does what a command says.
    pub run: Rc<dyn Fn(Command)>,
    /// N: quick add on Bugün, "Yeni görev" on Görevler (`H7`); `true` when the screen has one.
    pub new: Rc<dyn Fn() -> bool>,
    /// Whether the evening look is on, for the theme command's text.
    pub evening: Rc<dyn Fn() -> bool>,
    /// The tags the user sees, as the strip shows them (`E2`, `E3`).
    pub tags: Rc<dyn Fn() -> Vec<Shown>>,
    /// Selects a tag on the strip, or unselects it (`E6`).
    pub toggle_tag: Rc<dyn Fn(Uuid) -> Toggled>,
    /// The extra modules the user may use: the screens of the others are not offered (`M1`).
    pub modules: Rc<dyn Fn() -> Vec<String>>,
}

/// Fills `Search` and answers it. Clones share the same state.
pub struct SearchPanel<W: ComponentHandle + 'static> {
    inner: Rc<Inner<W>>,
}

impl<W: ComponentHandle + 'static> Clone for SearchPanel<W> {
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
    pause: Timer,
}

#[derive(Default)]
struct State {
    typed: String,
    /// Tags to add to the filter, and those in it.
    suggested: Vec<Shown>,
    chosen: Vec<Shown>,
    no_such_tag: bool,
    too_many: bool,
    commands: Vec<Command>,
    found: Vec<SearchHit>,
    searching: SearchState,
    searched: String,
    /// The loop that follows the last search.
    following: Option<JoinHandle<()>>,
}

impl<W> SearchPanel<W>
where
    W: ComponentHandle + 'static,
    for<'a> Search<'a>: Global<'a, W>,
{
    /// Connects `Search` in `window`.
    pub fn attach(window: &W, around: Surroundings) -> Self {
        let keys = shortcuts::keys(Shortcut::Search, around.platform);
        let platform = around.platform;
        let panel = Self {
            inner: Rc::new(Inner {
                window: window.as_weak(),
                around,
                state: RefCell::default(),
                pause: Timer::default(),
            }),
        };
        let weak = Rc::downgrade(&panel.inner);
        let with = move |run: &dyn Fn(Self)| {
            if let Some(inner) = weak.upgrade() {
                run(Self { inner });
            }
        };
        let model = window.global::<Search<'_>>();
        model.set_keys(keys.into());
        model.set_enter(shortcuts::enter(platform).into());
        let on = with.clone();
        model.on_opened(move || on(&|panel| panel.typed("")));
        let on = with.clone();
        model.on_typed(move |text| on(&|panel| panel.typed(&text)));
        let on = with.clone();
        model.on_open_found(move |index| on(&|panel| panel.open_found(index)));
        let on = with.clone();
        model.on_run(move |index| on(&|panel| panel.run(index)));
        let on = with.clone();
        model.on_add_tag(move |index| on(&|panel| panel.add_tag(index)));
        let on = with.clone();
        model.on_remove_tag(move |index| on(&|panel| panel.remove_tag(index)));
        let weak = Rc::downgrade(&panel.inner);
        model.on_pressed(move |text, command, alt, shift, repeat| {
            let press = Press {
                key: &text,
                command,
                alt,
                shift,
                repeat,
                covered: false,
            };
            weak.upgrade()
                .is_some_and(|inner| Self { inner }.pressed(&press))
        });
        panel
    }

    /// A shortcut on the page; `true` when it did something.
    fn pressed(&self, press: &Press<'_>) -> bool {
        match shortcuts::shortcut(press) {
            Some(Shortcut::Search) => {
                self.show_window(true);
                true
            }
            Some(Shortcut::Theme) => {
                (self.inner.around.run)(Command::Theme);
                true
            }
            Some(Shortcut::Session) => {
                (self.inner.around.run)(Command::Session);
                true
            }
            Some(Shortcut::New) => (self.inner.around.new)(),
            // The rest belong to screens that come with their modules (E8.5).
            _ => false,
        }
    }

    fn language(&self) -> Language {
        self.inner.around.localization.current().language
    }

    fn typed(&self, text: &str) {
        let language = self.language();
        let evening = (self.inner.around.evening)();
        let modules = (self.inner.around.modules)();
        let commands = search::matching(&Command::all(&modules), text, |command| {
            command.label(language, evening)
        });
        let (mode, term) = search::parse(text);
        let term: String = term.chars().take(LONGEST).collect();
        {
            let mut state = self.inner.state.borrow_mut();
            state.typed = text.to_owned();
            state.too_many = false;
            state.commands = commands;
            if let Some(previous) = state.following.take() {
                previous.abort();
            }
            if mode != Mode::All || term.is_empty() {
                state.found.clear();
                state.searching = SearchState::Idle;
                state.searched.clear();
            } else {
                state.searching = SearchState::Searching;
            }
        }
        self.inner.pause.stop();
        if mode == Mode::All && !term.is_empty() {
            let weak = Rc::downgrade(&self.inner);
            self.inner
                .pause
                .start(slint::TimerMode::SingleShot, PAUSE, move || {
                    if let Some(inner) = weak.upgrade() {
                        Self { inner }.search(term.clone());
                    }
                });
        }
        self.find_tags();
        self.show();
    }

    /// The tags to suggest for what is typed, and those chosen already.
    fn find_tags(&self) {
        let tags = (self.inner.around.tags)();
        let mut state = self.inner.state.borrow_mut();
        state.suggested = search::suggested_tags(&tags, &state.typed);
        state.no_such_tag = search::no_such_tag(&tags, &state.typed);
        state.chosen = tags.into_iter().filter(|tag| tag.selected).collect();
    }

    fn add_tag(&self, index: i32) {
        let tag = usize::try_from(index).ok().and_then(|index| {
            self.inner
                .state
                .borrow()
                .suggested
                .get(index)
                .map(|tag| tag.id)
        });
        if let Some(tag) = tag {
            let toggled = (self.inner.around.toggle_tag)(tag);
            self.inner.state.borrow_mut().too_many = toggled == Toggled::TooMany;
            self.find_tags();
            self.show();
        }
    }

    fn remove_tag(&self, index: i32) {
        let tag = usize::try_from(index).ok().and_then(|index| {
            self.inner
                .state
                .borrow()
                .chosen
                .get(index)
                .map(|tag| tag.id)
        });
        if let Some(tag) = tag {
            (self.inner.around.toggle_tag)(tag);
            self.inner.state.borrow_mut().too_many = false;
            self.find_tags();
            self.show();
        }
    }

    /// Asks the server, and keeps the answer current while it is shown.
    fn search(&self, term: String) {
        let mut observer = self.inner.around.store.observe(&search::results(&term));
        let weak = Rc::downgrade(&self.inner);
        let started = slint::spawn_local(async move {
            loop {
                let snapshot = observer.snapshot();
                let Some(inner) = weak.upgrade() else {
                    return;
                };
                {
                    let mut state = inner.state.borrow_mut();
                    match (&snapshot.status, snapshot.data) {
                        (Status::Failed(_), _) => state.searching = SearchState::Failed,
                        (_, Some(found)) => {
                            state.found = found.as_ref().clone();
                            state.searching = SearchState::Done;
                            state.searched.clone_from(&term);
                        }
                        (_, None) => state.searching = SearchState::Searching,
                    }
                }
                Self { inner }.show();
                if !observer.changed().await {
                    return;
                }
            }
        });
        match started {
            Ok(handle) => self.inner.state.borrow_mut().following = Some(handle),
            Err(error) => tracing::error!(%error, "the search cannot be followed"),
        }
    }

    fn open_found(&self, index: i32) {
        let item = usize::try_from(index)
            .ok()
            .and_then(|index| self.inner.state.borrow().found.get(index).cloned())
            .map(|hit| hit.item);
        if let Some(item) = item {
            self.show_window(false);
            (self.inner.around.open)(&item);
        }
    }

    fn run(&self, index: i32) {
        let command = usize::try_from(index)
            .ok()
            .and_then(|index| self.inner.state.borrow().commands.get(index).copied());
        if let Some(command) = command {
            self.show_window(false);
            (self.inner.around.run)(command);
        }
    }

    fn show_window(&self, open: bool) {
        if let Some(window) = self.inner.window.upgrade() {
            window.global::<Search<'_>>().set_open(open);
        }
    }

    fn show(&self) {
        let Some(window) = self.inner.window.upgrade() else {
            return;
        };
        let language = self.language();
        let evening = (self.inner.around.evening)();
        let platform = self.inner.around.platform;
        let state = self.inner.state.borrow();
        let model = window.global::<Search<'_>>();
        let found: Vec<FoundRow> = state
            .found
            .iter()
            .map(|hit| found_row(hit, language))
            .collect();
        let commands: Vec<CommandRow> = state
            .commands
            .iter()
            .map(|command| CommandRow {
                label: command.label(language, evening).into(),
                keys: command
                    .shortcut()
                    .map_or("", |shortcut| shortcuts::keys(shortcut, platform))
                    .into(),
                icon: icon_of(*command).into(),
            })
            .collect();
        let choices = |tags: &[Shown]| -> ModelRc<TagChoice> {
            let rows: Vec<TagChoice> = tags.iter().map(tag_choice).collect();
            ModelRc::new(VecModel::from(rows))
        };
        model.set_tags(choices(&state.suggested));
        model.set_chosen_tags(choices(&state.chosen));
        model.set_no_such_tag(state.no_such_tag);
        model.set_too_many(state.too_many);
        model.set_found(ModelRc::new(VecModel::from(found)));
        model.set_commands(ModelRc::new(VecModel::from(commands)));
        model.set_state(state.searching);
        model.set_searched(state.searched.as_str().into());
    }
}

/// A result with its kind and where it matched (`AR1`).
fn found_row(hit: &SearchHit, language: Language) -> FoundRow {
    let snippet = hit.snippet.as_deref().unwrap_or_default();
    let detail = match hit.field {
        SearchField::Title | SearchField::Unknown => String::new(),
        SearchField::Tag => language.fill(key!("search.byTag"), &[("tag", snippet)]),
        SearchField::Description | SearchField::Content if !snippet.is_empty() => {
            snippet.to_owned()
        }
        SearchField::Description => language.text(key!("search.fields.description")).to_owned(),
        SearchField::Content => language.text(key!("search.fields.content")).to_owned(),
    };
    FoundRow {
        title: hit.item.title.as_str().into(),
        kind: hit.item.kind.as_str().into(),
        detail: detail.into(),
    }
}

/// A tag as its chip draws it (`E3`).
fn tag_choice(tag: &Shown) -> TagChoice {
    TagChoice {
        name: tag.name.as_str().into(),
        team: tag.team.is_some(),
        team_name: tag.team_name.as_str().into(),
        color: tag
            .rgb()
            .map_or(Color::from_argb_u8(0, 0, 0, 0), |[red, green, blue]| {
                Color::from_rgb_u8(red, green, blue)
            }),
    }
}

/// The key `Search.command-icon` draws.
fn icon_of(command: Command) -> &'static str {
    match command {
        Command::Session => "session",
        Command::Theme => "theme",
        Command::Settings => "settings",
        Command::GoTo(screen) => screen.key(),
    }
}

#[cfg(test)]
mod tests {
    use client_core::route::Screen;

    use super::*;

    #[test]
    fn commands_draw_their_own_icon() {
        assert_eq!(icon_of(Command::Theme), "theme");
        assert_eq!(icon_of(Command::GoTo(Screen::Tasks)), "tasks");
    }
}
