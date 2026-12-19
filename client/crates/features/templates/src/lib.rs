//! Goal templates (T8.7.7, PRD `ŞB1`–`ŞB3`). The screen is `ui/slint/features/templates`.
//!
//! - The gallery comes in its sections: ready-made, one's own kept, "Paylaştıklarım" and
//!   "Benimle paylaşılanlar" (`ŞB3`); the server returns only what the user may see (`V9`).
//! - Using a template shows what it will make and on which days before anything is made (`ŞB2`);
//!   the new goal then opens.
//! - One's own template is shared with all friends or chosen ones, or kept (`V1`), and deleted
//!   with a second press.
//!
//! Everything here runs on the interface thread; the [`Store`] does the waiting.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use chrono::{Datelike, Local, NaiveDate};
use client_core::api::{ApiError, Change, Nothing, Submission};
use client_core::clock::Clock;
use client_core::contracts::social::Friend;
use client_core::contracts::templates::{Template, TemplateKind, UseTemplateRequest, UsedTemplate};
use client_core::i18n::{Key, Localization};
use client_core::key;
use client_core::social;
use client_core::state::{Data, Mutation, Query, Status, Store, Topic};
use client_core::templates::{self, Audience, UseWrong};
use client_ui::templates::{
    Day, FriendChoice, PlannedLine, TabItem, TemplateGroup, TemplateLine, TemplatesPage,
};
use slint::{ComponentHandle, Global, JoinHandle, ModelRc, SharedString, VecModel, Weak};
use uuid::Uuid;

/// What the screen needs from the app.
pub struct Surroundings {
    pub store: Store,
    pub localization: Localization,
    pub clock: Arc<dyn Clock>,
    /// Opens what a template made.
    pub opened: Rc<dyn Fn(TemplateKind, Uuid)>,
}

/// Fills `TemplatesPage` and answers it. Clones share the same state.
pub struct TemplatesPanel<W: ComponentHandle + 'static> {
    inner: Rc<Inner<W>>,
}

impl<W: ComponentHandle + 'static> Clone for TemplatesPanel<W> {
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
    /// The user's time zone, sent with a template's use.
    timezone: Option<String>,
    search: String,
    reading: Option<JoinHandle<()>>,
    templates: Option<Arc<Vec<Template>>>,
    status: Option<Status>,
    /// The template being used and what is wrong with it.
    using: Option<Uuid>,
    use_wrong: Option<UseWrong>,
    use_busy: bool,
    use_failed: bool,
    use_with: Submission,
    /// The template being shared, its audience and the friends chosen.
    sharing: Option<Uuid>,
    audience: Audience,
    chosen: Vec<Uuid>,
    missing: bool,
    share_busy: bool,
    share_failed: bool,
    share_with: Submission,
    friends: Option<Arc<Vec<Friend>>>,
    friends_status: Option<Status>,
    friends_reading: Option<JoinHandle<()>>,
    /// The template whose delete was pressed once, and one being deleted.
    confirming: Option<Uuid>,
    deleting: Option<Uuid>,
    delete_failed: Option<Uuid>,
}

impl<W> TemplatesPanel<W>
where
    W: ComponentHandle + 'static,
    for<'a> TemplatesPage<'a>: Global<'a, W>,
{
    /// Connects `TemplatesPage` in `window`. Nothing is read until the screen is opened.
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
        let model = window.global::<TemplatesPage<'_>>();
        let on = with.clone();
        model.on_retry(move || {
            on(&|panel| panel.inner.around.store.invalidate(&[Topic::Templates]));
        });
        let on = with.clone();
        model.on_searched(move |text| on(&|panel| panel.search(&text)));
        let on = with.clone();
        model.on_use(move |id| on(&|panel| panel.start_use(&id)));
        let on = with.clone();
        model.on_use_edited(move || on(&|panel| panel.show()));
        let on = with.clone();
        model.on_create(move || on(&|panel| panel.create()));
        let on = with.clone();
        model.on_cancel_use(move || {
            on(&|panel| {
                panel.inner.state.borrow_mut().using = None;
                panel.show();
            });
        });
        let on = with.clone();
        model.on_share(move |id| on(&|panel| panel.start_share(&id)));
        let on = with.clone();
        model.on_audience_chosen(move |index| on(&|panel| panel.choose_audience(index)));
        let on = with.clone();
        model.on_friend_toggled(move |id| on(&|panel| panel.toggle_friend(&id)));
        let on = with.clone();
        model.on_save_share(move || on(&|panel| panel.save_share()));
        let on = with.clone();
        model.on_cancel_share(move || {
            on(&|panel| {
                panel.inner.state.borrow_mut().sharing = None;
                panel.show();
            });
        });
        model.on_delete(move |id| with(&|panel| panel.delete(&id)));
        panel
    }

    /// Starts with a user signed in, in `timezone`.
    pub fn follow(&self, timezone: &str) {
        self.forget();
        self.inner.state.borrow_mut().timezone = Some(timezone.to_owned());
    }

    /// The screen is in sight: the gallery is read.
    pub fn open(&self) {
        if self.inner.state.borrow().reading.is_none() {
            self.read();
        }
        self.show();
    }

    fn search(&self, typed: &str) {
        if self.inner.state.borrow().search == typed.trim() {
            return;
        }
        typed
            .trim()
            .clone_into(&mut self.inner.state.borrow_mut().search);
        self.read();
    }

    fn read(&self) {
        let query = {
            let mut state = self.inner.state.borrow_mut();
            if state.timezone.is_none() {
                return;
            }
            if let Some(handle) = state.reading.take() {
                handle.abort();
            }
            state.templates = None;
            state.status = None;
            templates::templates(&state.search)
        };
        let reading = self.watch(query, |state, status, data| {
            state.status = Some(status);
            if data.is_some() {
                state.templates = data;
            }
        });
        self.inner.state.borrow_mut().reading = reading;
        self.show();
    }

    /// Follows `query` until the session ends; then everything is forgotten.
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
                arrived(
                    &mut inner.state.borrow_mut(),
                    snapshot.status,
                    snapshot.data,
                );
                Self { inner }.show();
                if !observer.changed().await {
                    break;
                }
            }
            if let Some(inner) = weak.upgrade() {
                Self { inner }.forget();
            }
        });
        match started {
            Ok(handle) => Some(handle),
            Err(error) => {
                tracing::error!(%error, "the templates cannot be followed");
                None
            }
        }
    }

    fn forget(&self) {
        {
            let mut state = self.inner.state.borrow_mut();
            let state = &mut *state;
            for handle in state
                .reading
                .take()
                .into_iter()
                .chain(state.friends_reading.take())
            {
                handle.abort();
            }
            *state = State::default();
        }
        self.show();
    }

    fn template(&self, id: Uuid) -> Option<Template> {
        self.inner
            .state
            .borrow()
            .templates
            .iter()
            .flat_map(|list| list.iter())
            .find(|template| template.id == id)
            .cloned()
    }

    fn start_use(&self, id: &str) {
        let Some(template) = Uuid::parse_str(id).ok().and_then(|id| self.template(id)) else {
            return;
        };
        {
            let mut state = self.inner.state.borrow_mut();
            state.using = Some(template.id);
            state.sharing = None;
            state.use_wrong = None;
            state.use_failed = false;
        }
        if let Some(window) = self.inner.window.upgrade() {
            let model = window.global::<TemplatesPage<'_>>();
            model.set_use_title(template.title.as_str().into());
            let today = self
                .inner
                .around
                .clock
                .now()
                .with_timezone(&Local)
                .date_naive();
            model.set_use_start(day_of(Some(today)));
        }
        self.show();
    }

    /// What is typed in the use panel: its title and start.
    fn typed(&self) -> (String, Option<NaiveDate>) {
        self.inner
            .window
            .upgrade()
            .map_or((String::new(), None), |window| {
                let model = window.global::<TemplatesPage<'_>>();
                (
                    model.get_use_title().to_string(),
                    date_of(&model.get_use_start()),
                )
            })
    }

    fn create(&self) {
        let Some(template) = self
            .inner
            .state
            .borrow()
            .using
            .and_then(|id| self.template(id))
        else {
            return;
        };
        let (title, start) = self.typed();
        let dated = template.kind != TemplateKind::Notebook;
        let checked = templates::to_use(&title, start, dated);
        let (mut submission, timezone) = {
            let mut state = self.inner.state.borrow_mut();
            if state.use_busy {
                return;
            }
            state.use_failed = false;
            state.use_wrong = checked.as_ref().err().copied();
            if state.use_wrong.is_some() {
                drop(state);
                self.show();
                return;
            }
            state.use_busy = true;
            (
                std::mem::take(&mut state.use_with),
                state.timezone.clone().unwrap_or_default(),
            )
        };
        self.show();
        let Ok((title, start_date)) = checked else {
            return;
        };
        let request = UseTemplateRequest {
            title: Some(title),
            timezone,
            start_date,
        };
        // What it makes is in many lists: each kind it can make is read again.
        let made = ["goal", "task", "routine", "tracker", "page", "notebook"].map(Topic::kind);
        let mutation =
            Mutation::new(Change::post(format!("/templates/{}/use", template.id)).json(&request))
                .affects(made.into_iter().chain([Topic::Items, Topic::Board]));
        let store = self.inner.around.store.clone();
        let weak = Rc::downgrade(&self.inner);
        self.spawn(async move {
            let answer: Result<UsedTemplate, ApiError> =
                store.submit(&mut submission, mutation).await;
            let Some(inner) = weak.upgrade() else {
                return;
            };
            let panel = Self { inner };
            let used = {
                let mut state = panel.inner.state.borrow_mut();
                state.use_busy = false;
                match answer {
                    Ok(used) => {
                        state.using = None;
                        Some(used)
                    }
                    Err(error) => {
                        tracing::warn!(area = "templates", code = ?error.failure, "a template was not used");
                        state.use_failed = true;
                        state.use_with = submission;
                        None
                    }
                }
            };
            panel.show();
            if let Some(used) = used {
                (panel.inner.around.opened)(used.kind, used.item_id);
            }
        });
    }

    fn start_share(&self, id: &str) {
        let Some(template) = Uuid::parse_str(id).ok().and_then(|id| self.template(id)) else {
            return;
        };
        {
            let mut state = self.inner.state.borrow_mut();
            state.sharing = Some(template.id);
            state.using = None;
            state.audience = Audience::of(template.visibility);
            state.chosen.clone_from(&template.shared_with);
            state.missing = false;
            state.share_failed = false;
        }
        self.read_friends();
        self.show();
    }

    fn choose_audience(&self, index: i32) {
        let chosen = usize::try_from(index)
            .ok()
            .and_then(|index| Audience::ALL.get(index).copied());
        if let Some(audience) = chosen {
            let mut state = self.inner.state.borrow_mut();
            state.audience = audience;
            state.missing = false;
        }
        self.read_friends();
        self.show();
    }

    /// The friends are read once chosen friends are asked for.
    fn read_friends(&self) {
        {
            let state = self.inner.state.borrow();
            if state.audience != Audience::Selected || state.friends_reading.is_some() {
                return;
            }
        }
        let reading = self.watch(social::friends(), |state, status, data| {
            state.friends_status = Some(status);
            if data.is_some() {
                state.friends = data;
            }
        });
        self.inner.state.borrow_mut().friends_reading = reading;
    }

    fn toggle_friend(&self, id: &str) {
        let Ok(id) = Uuid::parse_str(id) else {
            return;
        };
        {
            let mut state = self.inner.state.borrow_mut();
            if let Some(at) = state.chosen.iter().position(|chosen| *chosen == id) {
                state.chosen.remove(at);
            } else {
                state.chosen.push(id);
                state.missing = false;
            }
        }
        self.show();
    }

    fn save_share(&self) {
        let (id, request, mut submission) = {
            let mut state = self.inner.state.borrow_mut();
            let Some(id) = state.sharing else {
                return;
            };
            if state.share_busy {
                return;
            }
            state.share_failed = false;
            let Some(request) = templates::sharing(state.audience, &state.chosen) else {
                state.missing = true;
                drop(state);
                self.show();
                return;
            };
            state.share_busy = true;
            (id, request, std::mem::take(&mut state.share_with))
        };
        self.show();
        let mutation = Mutation::new(Change::patch(format!("/templates/{id}")).json(&request))
            .affects([Topic::Templates]);
        let store = self.inner.around.store.clone();
        let weak = Rc::downgrade(&self.inner);
        self.spawn(async move {
            let answer: Result<Template, ApiError> = store.submit(&mut submission, mutation).await;
            let Some(inner) = weak.upgrade() else {
                return;
            };
            {
                let mut state = inner.state.borrow_mut();
                state.share_busy = false;
                match answer {
                    Ok(_) => state.sharing = None,
                    Err(error) => {
                        tracing::warn!(area = "templates", code = ?error.failure, "a template was not shared");
                        state.share_failed = true;
                        state.share_with = submission;
                    }
                }
            }
            Self { inner }.show();
        });
    }

    /// The first press asks; the second deletes.
    fn delete(&self, id: &str) {
        let Ok(id) = Uuid::parse_str(id) else {
            return;
        };
        {
            let mut state = self.inner.state.borrow_mut();
            if state.deleting.is_some() {
                return;
            }
            state.delete_failed = None;
            if state.confirming != Some(id) {
                state.confirming = Some(id);
                drop(state);
                self.show();
                return;
            }
            state.confirming = None;
            state.deleting = Some(id);
        }
        self.show();
        let mutation =
            Mutation::new(Change::delete(format!("/templates/{id}"))).affects([Topic::Templates]);
        let store = self.inner.around.store.clone();
        let weak = Rc::downgrade(&self.inner);
        self.spawn(async move {
            let mut submission = Submission::default();
            let answer: Result<Nothing, ApiError> = store.submit(&mut submission, mutation).await;
            let Some(inner) = weak.upgrade() else {
                return;
            };
            {
                let mut state = inner.state.borrow_mut();
                state.deleting = None;
                if let Err(error) = answer {
                    tracing::warn!(area = "templates", code = ?error.failure, "a template was not deleted");
                    state.delete_failed = Some(id);
                }
            }
            Self { inner }.show();
        });
    }

    fn spawn(&self, work: impl std::future::Future<Output = ()> + 'static) {
        if let Err(error) = slint::spawn_local(work) {
            tracing::error!(%error, "a template change cannot start");
        }
    }

    fn show(&self) {
        let Some(window) = self.inner.window.upgrade() else {
            return;
        };
        let model = window.global::<TemplatesPage<'_>>();
        let locale = self.inner.around.localization.current();
        let language = locale.language;
        let (title, start) = (
            model.get_use_title().to_string(),
            date_of(&model.get_use_start()),
        );
        let state = self.inner.state.borrow();
        let failed = matches!(state.status, Some(Status::Failed(_)));
        let list = state.templates.as_deref();
        model.set_loading(state.reading.is_some() && list.is_none() && !failed);
        model.set_failed(list.is_none() && failed);
        let all = list.map_or(&[][..], Vec::as_slice);
        model.set_groups(rows(templates::by_section(all).into_iter().map(
            |(section, in_it)| TemplateGroup {
                title: language.text(section.text()).into(),
                templates: rows(in_it.into_iter().map(|template| TemplateLine {
                    id: template.id.to_string().into(),
                    title: template.title.as_str().into(),
                    summary: templates::summary(&template.body, language).into(),
                    audience: templates::audience_text(template, language).into(),
                    description: template.description.as_deref().unwrap_or_default().into(),
                    mine: templates::section_of(template) == templates::Section::Mine
                        || templates::section_of(template) == templates::Section::Shared,
                    confirming: state.confirming == Some(template.id),
                    deleting: state.deleting == Some(template.id),
                    failed: state.delete_failed == Some(template.id),
                })),
            },
        )));

        // Using one: what it makes on which days, before anything is made (`ŞB2`).
        let using = state.using.and_then(|id| all.iter().find(|t| t.id == id));
        model.set_using(id_text(using.map(|template| template.id)));
        model.set_use_dated(using.is_some_and(|template| template.kind != TemplateKind::Notebook));
        let planned = match (using, start) {
            (Some(template), Some(start)) => templates::plan(template, title.trim(), start),
            _ => Vec::new(),
        };
        model.set_planned(rows(planned.iter().map(|planned| {
            PlannedLine {
                kind: Key::find(&format!("items.kinds.{}", planned.kind))
                    .map_or("", |key| language.text(key))
                    .into(),
                title: planned.title.as_str().into(),
                when: planned.when(locale).into(),
            }
        })));
        let wrong = |which: UseWrong| match state.use_wrong {
            Some(it) if it == which => SharedString::from(language.text(which.text())),
            _ => SharedString::new(),
        };
        model.set_use_title_error(wrong(UseWrong::Title));
        model.set_use_start_error(wrong(UseWrong::Start));
        model.set_use_busy(state.use_busy);
        model.set_use_failed(state.use_failed);

        // Sharing one's own (`ŞB3`).
        model.set_sharing(id_text(state.sharing));
        model.set_audiences(rows(Audience::ALL.into_iter().map(|audience| TabItem {
            text: language.text(audience.text()).into(),
            ..TabItem::default()
        })));
        model.set_audience(
            Audience::ALL
                .iter()
                .position(|audience| *audience == state.audience)
                .and_then(|index| i32::try_from(index).ok())
                .unwrap_or_default(),
        );
        let friends = state.friends.as_deref().map_or(&[][..], Vec::as_slice);
        model.set_friends(rows(friends.iter().map(|friend| FriendChoice {
            id: friend.user_id.to_string().into(),
            name: friend.display_name.as_str().into(),
            on: state.chosen.contains(&friend.user_id),
        })));
        model.set_friends_note(
            if state.friends.is_none() {
                if matches!(state.friends_status, Some(Status::Failed(_))) {
                    language.text(key!("templates.loadFailed"))
                } else {
                    language.text(key!("common.loading"))
                }
            } else if friends.is_empty() {
                language.text(key!("templates.share.noFriends"))
            } else {
                ""
            }
            .into(),
        );
        model.set_share_error(if state.missing {
            language.text(key!("templates.share.pickOne")).into()
        } else {
            SharedString::new()
        });
        model.set_share_busy(state.share_busy);
        model.set_share_failed(state.share_failed);
    }
}

fn id_text(id: Option<Uuid>) -> SharedString {
    id.map_or_else(SharedString::new, |id| id.to_string().into())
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

fn rows<T: Clone + 'static>(rows: impl Iterator<Item = T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(rows.collect::<Vec<_>>()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_day_goes_to_the_field_and_back() {
        let date = NaiveDate::from_ymd_opt(2027, 1, 5);
        assert_eq!(date_of(&day_of(date)), date);
        assert_eq!(date_of(&Day::default()), None);
    }
}
