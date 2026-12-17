//! Tags (T8.4.8, PRD `E1`–`E7`, ADR-0027): the strip at the top, the app-wide filter it turns on,
//! and the Tags screen. The screens are in `ui/slint/features/tags`.
//!
//! - The strip's selection is kept on the device for each user (`E7`). Tags that were deleted or
//!   are no longer seen drop out of it without a word.
//! - While something is selected, the server says which visible objects carry one of the selected
//!   tags; screens keep only those through [`TagFilter`].
//! - Tags have no live event: the user's own changes and a reconnect bring them up to date.
//!
//! Everything here runs on the interface thread; the [`Store`] does the waiting.

use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;
use std::sync::Arc;

use client_core::api::{ApiError, Change, Failure, Nothing, Submission};
use client_core::colors;
use client_core::contracts::error::ErrorCode;
use client_core::contracts::items::{CreateTagRequest, SetTagOrderRequest, Tag, UpdateTagRequest};
use client_core::contracts::teams::Team;
use client_core::preferences::DevicePreferences;
use client_core::state::{Mutation, Query, Status, Store, Topic};
use client_core::tags::{self, Filter, TagFilter, Toggled};
use client_ui::tags::{TagNote, TagProblem, TagRow, Tags};
use slint::{Color, ComponentHandle, Global, JoinHandle, ModelRc, VecModel, Weak};
use uuid::Uuid;

/// What the tags need from the app.
pub struct Surroundings {
    pub store: Store,
    pub preferences: DevicePreferences,
    /// The filter the screens follow.
    pub filter: TagFilter,
}

/// Fills `Tags` and answers it. Clones share the same state.
pub struct TagsPanel<W: ComponentHandle + 'static> {
    inner: Rc<Inner<W>>,
}

impl<W: ComponentHandle + 'static> Clone for TagsPanel<W> {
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
    user: Option<Uuid>,
    tags: Option<Arc<Vec<Tag>>>,
    teams: Option<Arc<Vec<Team>>>,
    loading: bool,
    load_failed: bool,
    selected: BTreeSet<Uuid>,
    too_many: bool,
    filter_failed: bool,
    busy: bool,
    problem: TagProblem,
    done: i32,
    /// The loops that follow the tags and the teams while someone is signed in.
    following: Vec<JoinHandle<()>>,
    /// The loop that follows the objects of the selection.
    filtering: Option<JoinHandle<()>>,
    submissions: HashMap<String, Submission>,
}

impl<W> TagsPanel<W>
where
    W: ComponentHandle + 'static,
    for<'a> Tags<'a>: Global<'a, W>,
{
    /// Connects `Tags` in `window`. Nothing is read until [`follow`](Self::follow).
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
        let model = window.global::<Tags<'_>>();
        let on = with.clone();
        model.on_toggle(move |id| on(&|panel| panel.toggle(&id)));
        let on = with.clone();
        model.on_clear(move || on(&|panel| panel.clear()));
        let on = with.clone();
        model.on_retry(move || on(&|panel| panel.retry()));
        let on = with.clone();
        model.on_create(move |name, color| on(&|panel| panel.create(&name, &color)));
        let on = with.clone();
        model.on_update(move |id, name, color| on(&|panel| panel.update(&id, &name, &color)));
        let on = with.clone();
        model.on_remove(move |id| on(&|panel| panel.remove(&id)));
        model.on_move(move |id, by| with(&|panel| panel.shift(&id, by)));
        panel
    }

    /// Starts with `user` signed in: their selection, their tags and the filter.
    pub fn follow(&self, user: Uuid) {
        self.stop();
        let selected = self
            .inner
            .around
            .preferences
            .current()
            .selected_tags
            .get(&user)
            .cloned()
            .unwrap_or_default();
        {
            let mut state = self.inner.state.borrow_mut();
            state.user = Some(user);
            state.selected = selected;
            state.loading = true;
        }
        let tags_loop = self.watch(tags::tags(), |panel, status, data| {
            panel.tags_arrived(status, data);
        });
        let teams_loop = self.watch(Query::new("/teams"), |panel, _, data| {
            panel.inner.state.borrow_mut().teams = data;
        });
        self.inner.state.borrow_mut().following =
            [tags_loop, teams_loop].into_iter().flatten().collect();
        self.refilter();
        self.show();
    }

    /// Follows `query` for as long as the session lasts; at its end everything is forgotten.
    fn watch<T: client_core::state::Data>(
        &self,
        query: Query<T>,
        arrived: fn(&Self, &Status, Option<Arc<T>>),
    ) -> Option<JoinHandle<()>> {
        let mut observer = self.inner.around.store.observe(&query);
        let weak = Rc::downgrade(&self.inner);
        let started = slint::spawn_local(async move {
            loop {
                let snapshot = observer.snapshot();
                let Some(inner) = weak.upgrade() else {
                    return;
                };
                let panel = Self { inner };
                arrived(&panel, &snapshot.status, snapshot.data);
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
                tracing::error!(%error, "the tags cannot be followed");
                None
            }
        }
    }

    fn tags_arrived(&self, status: &Status, data: Option<Arc<Vec<Tag>>>) {
        let pruned = {
            let mut state = self.inner.state.borrow_mut();
            state.loading = *status == Status::Loading;
            state.load_failed = matches!(status, Status::Failed(_));
            let Some(tags) = data else {
                return;
            };
            state.tags = Some(Arc::clone(&tags));
            // `E7`: what is no longer seen drops out of the selection.
            let kept = tags::still_visible(&state.selected, &tags);
            if kept == state.selected {
                false
            } else {
                state.selected = kept;
                true
            }
        };
        if pruned {
            self.save();
            self.refilter();
        }
    }

    /// Asks for the objects of the selection again, or turns the filter off without one.
    fn refilter(&self) {
        let selected = {
            let mut state = self.inner.state.borrow_mut();
            if let Some(previous) = state.filtering.take() {
                previous.abort();
            }
            state.filter_failed = false;
            state.selected.clone()
        };
        let filter = &self.inner.around.filter;
        if selected.is_empty() {
            filter.set(Filter::default());
            return;
        }
        let on = Filter::on(selected.clone());
        filter.set(on.clone());
        let mut observer = self.inner.around.store.observe(&tags::tagged(&selected));
        let weak = Rc::downgrade(&self.inner);
        let started = slint::spawn_local(async move {
            loop {
                let snapshot = observer.snapshot();
                let Some(inner) = weak.upgrade() else {
                    return;
                };
                if let Some(answer) = &snapshot.data {
                    inner.around.filter.set(on.answered(answer));
                }
                inner.state.borrow_mut().filter_failed =
                    matches!(snapshot.status, Status::Failed(_));
                Self { inner }.show();
                if !observer.changed().await {
                    return;
                }
            }
        });
        match started {
            Ok(handle) => self.inner.state.borrow_mut().filtering = Some(handle),
            Err(error) => tracing::error!(%error, "the tag filter cannot be followed"),
        }
    }

    /// Keeps the selection on the device for this user (`E7`).
    fn save(&self) {
        let (user, selected) = {
            let state = self.inner.state.borrow();
            (state.user, state.selected.clone())
        };
        let Some(user) = user else {
            return;
        };
        self.inner.around.preferences.update(|preferences| {
            if selected.is_empty() {
                preferences.selected_tags.remove(&user);
            } else {
                preferences.selected_tags.insert(user, selected);
            }
        });
    }

    fn stop(&self) {
        let mut state = self.inner.state.borrow_mut();
        for handle in state.following.drain(..) {
            handle.abort();
        }
        if let Some(handle) = state.filtering.take() {
            handle.abort();
        }
    }

    /// Signed out: the strip empties and the filter is off.
    fn forget(&self) {
        self.stop();
        *self.inner.state.borrow_mut() = State::default();
        self.inner.around.filter.set(Filter::default());
        self.show();
    }

    fn toggle(&self, id: &str) {
        let Ok(id) = Uuid::parse_str(id) else {
            return;
        };
        let toggled = {
            let mut state = self.inner.state.borrow_mut();
            let toggled = tags::toggle(&mut state.selected, id);
            state.too_many = toggled == Toggled::TooMany;
            toggled
        };
        if toggled != Toggled::TooMany {
            self.save();
            self.refilter();
        }
        self.show();
    }

    fn clear(&self) {
        {
            let mut state = self.inner.state.borrow_mut();
            state.selected.clear();
            state.too_many = false;
        }
        self.save();
        self.refilter();
        self.show();
    }

    fn retry(&self) {
        if let Some(user) = self.inner.state.borrow().user {
            self.follow(user);
        }
    }

    fn create(&self, name: &str, color: &str) {
        let name = name.trim();
        if name.is_empty() {
            return;
        }
        let body = CreateTagRequest {
            name: name.to_owned(),
            color: (!color.is_empty()).then(|| color.to_owned()),
        };
        self.send::<Tag>(
            "create".to_owned(),
            Mutation::new(Change::post("/tags").json(&body)).affects([Topic::Tags]),
        );
    }

    fn update(&self, id: &str, name: &str, color: &str) {
        let name = name.trim();
        if name.is_empty() {
            return;
        }
        let body = UpdateTagRequest {
            name: Some(name.to_owned()),
            // Empty takes the color away.
            color: Some(color.to_owned()),
        };
        self.send::<Tag>(
            format!("update {id}"),
            Mutation::new(Change::patch(format!("/tags/{id}")).json(&body)).affects([Topic::Tags]),
        );
    }

    fn remove(&self, id: &str) {
        self.send::<Nothing>(
            format!("remove {id}"),
            Mutation::new(Change::delete(format!("/tags/{id}")))
                .affects([Topic::Tags, Topic::Items]),
        );
    }

    /// Moves a tag one place in the user's own order (`E5a`).
    fn shift(&self, id: &str, by: i32) {
        let Ok(id) = Uuid::parse_str(id) else {
            return;
        };
        let Some(tags) = self.inner.state.borrow().tags.clone() else {
            return;
        };
        let Some(order) = tags::moved(&tags, id, by) else {
            return;
        };
        let body = SetTagOrderRequest {
            tag_ids: order.clone(),
        };
        let mutation = Mutation::new(Change::put("/tags/order").json(&body))
            .edit(&tags::tags(), move |list| tags::in_order(list, &order))
            .affects([Topic::Tags]);
        self.send::<Nothing>(format!("order {}", body_key(&body.tag_ids)), mutation);
    }

    /// Sends a change; one at a time, and the same change again goes with the same key.
    fn send<R: client_core::state::Data>(&self, key: String, mutation: Mutation) {
        let mut submission = {
            let mut state = self.inner.state.borrow_mut();
            if state.busy {
                return;
            }
            state.busy = true;
            state.problem = TagProblem::None;
            state.submissions.remove(&key).unwrap_or_default()
        };
        self.show();
        let store = self.inner.around.store.clone();
        let weak = Rc::downgrade(&self.inner);
        let sent = slint::spawn_local(async move {
            let answer: Result<R, ApiError> = store.submit(&mut submission, mutation).await;
            let Some(inner) = weak.upgrade() else {
                return;
            };
            {
                let mut state = inner.state.borrow_mut();
                state.busy = false;
                match &answer {
                    Ok(_) => {
                        state.done += 1;
                    }
                    Err(error) => {
                        state.problem = problem(error);
                        state.submissions.insert(key, submission);
                    }
                }
            }
            if let Err(error) = &answer {
                tracing::warn!(area = "tags", code = ?error.failure, "a tag change failed");
            }
            Self { inner }.show();
        });
        if let Err(error) = sent {
            tracing::error!(%error, "a tag change cannot be sent");
            self.inner.state.borrow_mut().busy = false;
        }
    }

    fn show(&self) {
        let Some(window) = self.inner.window.upgrade() else {
            return;
        };
        let state = self.inner.state.borrow();
        let filter = self.inner.around.filter.current();
        let model = window.global::<Tags<'_>>();
        let tags = state.tags.as_deref().map_or(&[][..], Vec::as_slice);
        let teams = state.teams.as_deref().map_or(&[][..], Vec::as_slice);
        model.set_rows(ModelRc::new(VecModel::from(rows(
            tags,
            teams,
            &state.selected,
        ))));
        model.set_loading(state.loading);
        model.set_load_failed(state.load_failed);
        model.set_filtering(!state.selected.is_empty());
        model.set_note(note(
            state.too_many,
            state.filter_failed,
            filter.is_on() && filter.truncated,
        ));
        model.set_busy(state.busy);
        model.set_problem(state.problem);
        model.set_done(state.done);
    }
}

/// The rows of the strip and the screen, in the user's order (`E3`, `E5a`).
fn rows(tags: &[Tag], teams: &[Team], selected: &BTreeSet<Uuid>) -> Vec<TagRow> {
    let last = tags.len().saturating_sub(1);
    tags.iter()
        .enumerate()
        .map(|(place, tag)| {
            let team = tag
                .team_id
                .and_then(|id| teams.iter().find(|team| team.id == id));
            // A team tag takes its team's color; a personal one its own, or none.
            let code = match tag.team_id {
                Some(_) => team.map(|team| team.color.clone()).unwrap_or_default(),
                None => tag.color.clone().unwrap_or_default(),
            };
            TagRow {
                id: tag.id.to_string().into(),
                name: tag.name.as_str().into(),
                team: tag.team_id.is_some(),
                team_name: team.map(|team| team.name.as_str()).unwrap_or("").into(),
                color: color_of(&code, tag.team_id.is_some()),
                code: code.into(),
                selected: selected.contains(&tag.id),
                own: tag.team_id.is_none(),
                first: place == 0,
                last: place == last,
            }
        })
        .collect()
}

/// A team's tag needs a color to be filled with; until the team is known it is grey.
fn color_of(code: &str, team: bool) -> Color {
    match colors::channels(code) {
        Some([red, green, blue]) => Color::from_rgb_u8(red, green, blue),
        None if team => Color::from_rgb_u8(0x8a, 0x84, 0x7a),
        None => Color::from_argb_u8(0, 0, 0, 0),
    }
}

fn note(too_many: bool, failed: bool, truncated: bool) -> TagNote {
    if too_many {
        TagNote::TooMany
    } else if failed {
        TagNote::Failed
    } else if truncated {
        TagNote::Truncated
    } else {
        TagNote::None
    }
}

fn problem(error: &ApiError) -> TagProblem {
    match error.failure {
        Failure::Server(ErrorCode::Conflict) => TagProblem::NameTaken,
        _ => TagProblem::Failed,
    }
}

/// The same order sent again is the same change.
fn body_key(order: &[Uuid]) -> String {
    order
        .iter()
        .map(Uuid::to_string)
        .collect::<Vec<_>>()
        .join(",")
}

#[cfg(test)]
mod tests {
    use chrono::{TimeZone, Utc};
    use client_core::contracts::teams::TeamRole;

    use super::*;

    fn tag(n: u128, team: Option<u128>, color: Option<&str>) -> Tag {
        let at = Utc.with_ymd_and_hms(2026, 12, 17, 8, 0, 0).unwrap();
        Tag {
            id: Uuid::from_u128(n),
            team_id: team.map(Uuid::from_u128),
            name: format!("t{n}"),
            color: color.map(str::to_owned),
            created_at: at,
            updated_at: at,
        }
    }

    #[test]
    fn e3_team_tags_take_their_teams_color_and_personal_ones_their_own() {
        let at = Utc.with_ymd_and_hms(2026, 12, 17, 8, 0, 0).unwrap();
        let teams = [Team {
            id: Uuid::from_u128(100),
            name: "Ev".into(),
            color: "#16a34a".into(),
            logo_url: None,
            created_at: at,
            role: TeamRole::Member,
        }];
        let tags = [
            tag(1, None, Some("#ef4444")),
            tag(2, Some(100), Some("#000000")),
            tag(3, None, None),
        ];
        let shown = rows(&tags, &teams, &BTreeSet::from([Uuid::from_u128(2)]));
        assert!(!shown[0].team && shown[0].own && shown[0].first);
        assert_eq!(shown[0].code, "#ef4444");
        assert!(shown[1].team && !shown[1].own && shown[1].selected);
        assert_eq!(shown[1].code, "#16a34a");
        assert_eq!(shown[1].team_name, "Ev");
        assert_eq!(shown[2].code, "");
        assert_eq!(shown[2].color, Color::from_argb_u8(0, 0, 0, 0));
        assert!(shown[2].last && !shown[2].selected);
    }

    #[test]
    fn the_strip_says_the_most_pressing_thing() {
        assert_eq!(note(true, true, true), TagNote::TooMany);
        assert_eq!(note(false, true, true), TagNote::Failed);
        assert_eq!(note(false, false, true), TagNote::Truncated);
        assert_eq!(note(false, false, false), TagNote::None);
    }
}
