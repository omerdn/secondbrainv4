//! Teams (T8.7.3, PRD `TK1`–`TK5`, `TK7`, `V12`): the user's teams and the team invitations
//! waiting for them, creating and leaving a team, and a team's settings — its members and their
//! roles, the role × permission matrix, its tags and its notebooks. The screen is
//! `ui/slint/features/teams`.
//!
//! - Someone invited is listed as waiting and has no access until they say yes (`TK2`).
//! - Only admins and managers see a team's settings; to anyone else nothing of them is shown, not
//!   even the team's members (`TK5`). Admins change roles and the matrix; managers read the matrix.
//! - Only admins remove admins and managers (`TK7`); the last admin cannot leave or step down, and
//!   the server's 422 is said as such.
//! - The matrix is a draft until it is saved; the admin row is not edited (`TK3`).
//!
//! Everything here runs on the interface thread; the [`Store`] does the waiting.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use client_core::api::{ApiError, Change, Nothing, Submission};
use client_core::colors;
use client_core::contracts::items::{CreateTagRequest, Tag, TeamVisibilityMode};
use client_core::contracts::notebooks::{CreateTeamNotebookRequest, NotebookSummary};
use client_core::contracts::teams::{
    CreateTeamRequest, InviteToTeamByUsernameRequest, SetRoleRequest, Team, TeamDetail,
    TeamInvitation, TeamMatrix, TeamRole,
};
use client_core::i18n::{Key, Language, Localization};
use client_core::key;
use client_core::state::{Data, Mutation, Query, Status, Store, Topic};
use client_core::teams::{self, Permission, Refused};
use client_core::{notes, tags};
use client_ui::teams::{
    MatrixLine, MemberLine, PermissionCell, TeamInvitationLine, TeamLine, TeamNote,
    TeamNotebookLine, TeamTagLine, TeamsPage,
};
use client_ui::toggles::TabItem;
use slint::{Color, ComponentHandle, Global, JoinHandle, ModelRc, SharedString, VecModel, Weak};
use uuid::Uuid;

/// Opens a team's settings on the screen.
pub type Open = Rc<dyn Fn(Uuid)>;

/// What the screen needs from the app.
pub struct Surroundings {
    pub store: Store,
    pub localization: Localization,
    pub open: Open,
}

/// Fills `TeamsPage` and answers it. Clones share the same state.
pub struct TeamsPanel<W: ComponentHandle + 'static> {
    inner: Rc<Inner<W>>,
}

impl<W: ComponentHandle + 'static> Clone for TeamsPanel<W> {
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
    me: Option<Uuid>,
    teams: Option<Arc<Vec<Team>>>,
    teams_status: Option<Status>,
    invitations: Option<Arc<Vec<TeamInvitation>>>,
    following: Vec<JoinHandle<()>>,
    /// The team whose settings are open, and what is read for them.
    team: Option<Uuid>,
    detail: Option<Arc<TeamDetail>>,
    detail_status: Option<Status>,
    matrix: Option<Arc<TeamMatrix>>,
    matrix_status: Option<Status>,
    reading_matrix: bool,
    draft: Option<TeamMatrix>,
    tags: Option<Arc<Vec<Tag>>>,
    notebooks: Option<Arc<Vec<NotebookSummary>>>,
    settings: Vec<JoinHandle<()>>,
    busy: bool,
    note: Note,
    created: i32,
    submissions: HashMap<String, Submission>,
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
enum Note {
    #[default]
    None,
    Failed,
    LastAdmin,
    Name,
    InviteSent,
}

/// What a change is, for what is said once the server has answered.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// The fields empty when it goes through.
    Create,
    Invite,
    /// A 422 means the last admin.
    Membership,
    Matrix,
    Other,
}

impl<W> TeamsPanel<W>
where
    W: ComponentHandle + 'static,
    for<'a> TeamsPage<'a>: Global<'a, W>,
{
    /// Connects `TeamsPage` in `window`. Nothing is read until [`follow`](Self::follow).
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
        let model = window.global::<TeamsPage<'_>>();
        model.set_colors(rows(
            teams::COLORS.iter().map(|code| SharedString::from(*code)),
        ));
        let on = with.clone();
        model.on_create(move |name, color| on(&|panel| panel.create(&name, &color)));
        let on = with.clone();
        model.on_join(move |team| on(&|panel| panel.answer(&team, true)));
        let on = with.clone();
        model.on_decline(move |team| on(&|panel| panel.answer(&team, false)));
        let on = with.clone();
        model.on_leave(move |team| on(&|panel| panel.leave(&team)));
        let on = with.clone();
        model.on_open(move |team| {
            on(&|panel| {
                if let Ok(team) = Uuid::parse_str(&team) {
                    (panel.inner.around.open)(team);
                }
            });
        });
        let on = with.clone();
        model.on_retry(move || on(&|panel| panel.retry()));
        let on = with.clone();
        model.on_invite(move |name, role| on(&|panel| panel.invite(&name, role)));
        let on = with.clone();
        model.on_set_role(move |user, role| on(&|panel| panel.set_role(&user, role)));
        let on = with.clone();
        model.on_remove(move |user| on(&|panel| panel.remove(&user)));
        let on = with.clone();
        model.on_toggle(move |role, key| on(&|panel| panel.toggle(&role, &key)));
        let on = with.clone();
        model.on_save_matrix(move || on(&|panel| panel.save_matrix()));
        let on = with.clone();
        model.on_discard_matrix(move || on(&|panel| panel.discard_matrix()));
        let on = with.clone();
        model.on_add_tag(move |name| on(&|panel| panel.add_tag(&name)));
        let on = with.clone();
        model.on_delete_tag(move |tag| on(&|panel| panel.delete_tag(&tag)));
        model.on_create_notebook(move |title, visibility| {
            with(&|panel| panel.create_notebook(&title, visibility));
        });
        panel
    }

    /// Starts with user `me` signed in.
    pub fn follow(&self, me: Uuid) {
        self.stop();
        *self.inner.state.borrow_mut() = State {
            me: Some(me),
            ..State::default()
        };
        let mut watched: Vec<JoinHandle<()>> = Vec::new();
        watched.extend(self.watch(teams::teams(), |state, status, data| {
            state.teams_status = Some(status);
            if data.is_some() {
                state.teams = data;
            }
        }));
        watched.extend(self.watch(teams::invitations(), |state, _, data| {
            if data.is_some() {
                state.invitations = data;
            }
        }));
        self.inner.state.borrow_mut().following = watched;
        self.show();
    }

    /// The screen shows team `team`'s settings, or the list when `None`. What is read for one team
    /// is let go when another is shown.
    pub fn open(&self, team: Option<Uuid>) {
        if self.inner.state.borrow().team == team {
            return;
        }
        {
            let mut state = self.inner.state.borrow_mut();
            for handle in state.settings.drain(..) {
                handle.abort();
            }
            state.team = team;
            state.detail = None;
            state.detail_status = None;
            state.matrix = None;
            state.matrix_status = None;
            state.reading_matrix = false;
            state.draft = None;
            state.note = Note::None;
        }
        let signed_in = self.inner.state.borrow().me.is_some();
        if let (Some(team), true) = (team, signed_in) {
            let mut watched: Vec<JoinHandle<()>> = Vec::new();
            watched.extend(self.watch(teams::detail(team), |state, status, data| {
                state.detail_status = Some(status);
                if data.is_some() {
                    state.detail = data;
                }
            }));
            watched.extend(self.watch(tags::tags(), |state, _, data| {
                if data.is_some() {
                    state.tags = data;
                }
            }));
            watched.extend(self.watch(notes::notebooks(), |state, _, data| {
                if data.is_some() {
                    state.notebooks = data;
                }
            }));
            self.inner.state.borrow_mut().settings = watched;
        }
        self.show();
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
                arrived(
                    &mut inner.state.borrow_mut(),
                    snapshot.status,
                    snapshot.data,
                );
                let panel = Self { inner };
                panel.read_matrix();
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
                tracing::error!(%error, "the teams cannot be followed");
                None
            }
        }
    }

    /// The matrix is read once the team is known to be run by the user (`TK5`): to anyone else it
    /// is not even asked for.
    fn read_matrix(&self) {
        let team = {
            let mut state = self.inner.state.borrow_mut();
            let manages = state
                .detail
                .as_ref()
                .is_some_and(|detail| teams::can_manage(detail.team.role));
            match state.team {
                Some(team) if manages && !state.reading_matrix => {
                    state.reading_matrix = true;
                    team
                }
                _ => return,
            }
        };
        let watched = self.watch(teams::matrix(team), |state, status, data| {
            state.matrix_status = Some(status);
            if data.is_some() {
                state.matrix = data;
            }
        });
        self.inner.state.borrow_mut().settings.extend(watched);
    }

    fn stop(&self) {
        let mut state = self.inner.state.borrow_mut();
        let state = &mut *state;
        for handle in state.following.drain(..).chain(state.settings.drain(..)) {
            handle.abort();
        }
    }

    fn forget(&self) {
        self.stop();
        *self.inner.state.borrow_mut() = State::default();
        self.show();
    }

    fn retry(&self) {
        self.inner.around.store.invalidate(&[teams::topic()]);
    }

    fn team(&self) -> Option<Uuid> {
        self.inner.state.borrow().team
    }

    fn my_role(&self) -> Option<TeamRole> {
        let state = self.inner.state.borrow();
        state.detail.as_ref().map(|detail| detail.team.role)
    }

    fn create(&self, name: &str, color: &str) {
        let name = name.trim();
        if name.is_empty() || colors::channels(color).is_none() {
            return;
        }
        let body = CreateTeamRequest {
            name: name.to_owned(),
            color: color.to_owned(),
            logo_url: None,
        };
        self.submit::<Nothing>(
            Kind::Create,
            "create".into(),
            Mutation::new(Change::post("/teams").json(&body)).affects([teams::topic()]),
        );
    }

    /// Says yes or no to a team invitation; only a yes makes a membership (`TK2`).
    fn answer(&self, team: &str, yes: bool) {
        let Ok(team) = Uuid::parse_str(team) else {
            return;
        };
        let what = if yes { "join" } else { "decline" };
        self.submit::<Nothing>(
            Kind::Other,
            format!("{what} {team}"),
            Mutation::new(Change::post(format!("/teams/{team}/{what}")))
                .edit(&teams::invitations(), move |invitations| {
                    invitations.retain(|invitation| invitation.team_id != team);
                })
                .affects([
                    teams::topic(),
                    Topic::Notifications,
                    Topic::Tags,
                    Topic::Items,
                ]),
        );
    }

    fn leave(&self, team: &str) {
        let Ok(team) = Uuid::parse_str(team) else {
            return;
        };
        self.submit::<Nothing>(
            Kind::Membership,
            format!("leave {team}"),
            Mutation::new(Change::post(format!("/teams/{team}/leave"))).affects([
                teams::topic(),
                Topic::Tags,
                Topic::Items,
            ]),
        );
    }

    /// Invites by username; whether the name has an account is not said (`AK6`, `TK2`).
    fn invite(&self, username: &str, role: i32) {
        let username = username.trim().trim_start_matches('@');
        let (Some(team), Some(actor)) = (self.team(), self.my_role()) else {
            return;
        };
        let Some(role) = at(&teams::invitable(actor), role) else {
            return;
        };
        if username.is_empty() {
            return;
        }
        let body = InviteToTeamByUsernameRequest {
            username: username.to_owned(),
            role,
        };
        self.submit::<Nothing>(
            Kind::Invite,
            format!("invite {team} {username}"),
            Mutation::new(
                Change::post(format!("/teams/{team}/invitations/by-username")).json(&body),
            )
            .affects([teams::topic()]),
        );
    }

    fn set_role(&self, user: &str, role: i32) {
        let (Some(team), Ok(user), Some(role)) =
            (self.team(), Uuid::parse_str(user), at(&teams::ROLES, role))
        else {
            return;
        };
        self.submit::<Nothing>(
            Kind::Membership,
            format!("role {team} {user}"),
            Mutation::new(
                Change::put(format!("/teams/{team}/members/{user}/role"))
                    .json(&SetRoleRequest { role }),
            )
            .affects([teams::topic(), Topic::Items]),
        );
    }

    fn remove(&self, user: &str) {
        let (Some(team), Ok(user)) = (self.team(), Uuid::parse_str(user)) else {
            return;
        };
        self.submit::<Nothing>(
            Kind::Membership,
            format!("remove {team} {user}"),
            Mutation::new(Change::delete(format!("/teams/{team}/members/{user}")))
                .affects([teams::topic(), Topic::Items]),
        );
    }

    /// Turns a cell of the draft on or off; only admins edit, and not their own row (`TK3`).
    fn toggle(&self, role: &str, key: &str) {
        let (Some(role), Some(permission)) = (teams::parse_role(role), Permission::parse(key))
        else {
            return;
        };
        {
            let mut state = self.inner.state.borrow_mut();
            let admin = state
                .detail
                .as_ref()
                .is_some_and(|detail| detail.team.role == TeamRole::Admin);
            if !admin || role == TeamRole::Admin || state.busy {
                return;
            }
            let Some(current) = state
                .draft
                .clone()
                .or_else(|| state.matrix.as_deref().cloned())
            else {
                return;
            };
            let next = teams::with_permission(&current, role, permission);
            state.draft = (Some(&next) != state.matrix.as_deref()).then_some(next);
        }
        self.show();
    }

    fn save_matrix(&self) {
        let (Some(team), Some(draft)) = (self.team(), self.inner.state.borrow().draft.clone())
        else {
            return;
        };
        let saved = draft.clone();
        self.submit::<Nothing>(
            Kind::Matrix,
            format!("matrix {team}"),
            Mutation::new(Change::put(format!("/teams/{team}/matrix")).json(&draft))
                .edit(&teams::matrix(team), move |matrix| *matrix = saved.clone())
                .affects([teams::topic(), Topic::Items]),
        );
    }

    fn discard_matrix(&self) {
        self.inner.state.borrow_mut().draft = None;
        self.show();
    }

    fn add_tag(&self, name: &str) {
        let name = name.trim();
        let Some(team) = self.team() else {
            return;
        };
        if name.is_empty() {
            return;
        }
        let body = CreateTagRequest {
            name: name.to_owned(),
            color: None,
        };
        self.submit::<Nothing>(
            Kind::Create,
            format!("tag {team} {name}"),
            Mutation::new(Change::post(format!("/teams/{team}/tags")).json(&body))
                .affects([Topic::Tags]),
        );
    }

    fn delete_tag(&self, tag: &str) {
        let Ok(tag) = Uuid::parse_str(tag) else {
            return;
        };
        self.submit::<Nothing>(
            Kind::Other,
            format!("untag {tag}"),
            Mutation::new(Change::delete(format!("/tags/{tag}")))
                .edit(&tags::tags(), move |tags| {
                    tags.retain(|kept| kept.id != tag)
                })
                .affects([Topic::Tags, Topic::Items]),
        );
    }

    /// A notebook of the team's, seen by the whole team or the chosen people only (`V12`).
    fn create_notebook(&self, title: &str, visibility: i32) {
        let title = title.trim();
        let Some(team) = self.team() else {
            return;
        };
        if title.is_empty() {
            return;
        }
        let visibility = match visibility {
            1 => TeamVisibilityMode::Assignees,
            _ => TeamVisibilityMode::All,
        };
        let body = CreateTeamNotebookRequest {
            title: title.to_owned(),
            description: None,
            visibility: Some(visibility),
            editors: None,
            viewers: None,
        };
        self.submit::<Nothing>(
            Kind::Create,
            format!("notebook {team} {title}"),
            Mutation::new(Change::post(format!("/teams/{team}/notebooks")).json(&body))
                .affects([Topic::kind("notebook")]),
        );
    }

    fn submit<R: Data>(&self, kind: Kind, key: String, mutation: Mutation) {
        let mut submission = {
            let mut state = self.inner.state.borrow_mut();
            if state.busy {
                return;
            }
            state.busy = true;
            state.note = Note::None;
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
                settled(&mut state, kind, answer.as_ref().map(|_| ()));
                if answer.is_err() {
                    state.submissions.insert(key, submission);
                }
            }
            if let Err(error) = &answer {
                tracing::warn!(area = "teams", code = ?error.failure, "a team change failed");
            }
            Self { inner }.show();
        });
        if let Err(error) = sent {
            tracing::error!(%error, "a team change cannot be sent");
            self.inner.state.borrow_mut().busy = false;
        }
    }

    fn show(&self) {
        let Some(window) = self.inner.window.upgrade() else {
            return;
        };
        let state = self.inner.state.borrow();
        let language = self.inner.around.localization.current().language;
        let model = window.global::<TeamsPage<'_>>();
        let list = state.teams.as_deref().map_or(&[][..], Vec::as_slice);
        model.set_teams(rows(list.iter().map(|team| TeamLine {
            id: team.id.to_string().into(),
            name: team.name.as_str().into(),
            color: color(&team.color),
            role: role_text(language, team.role).into(),
            manages: teams::can_manage(team.role),
        })));
        let invitations = state.invitations.as_deref().map_or(&[][..], Vec::as_slice);
        model.set_invitations(rows(invitations.iter().map(|invitation| {
            TeamInvitationLine {
                team: invitation.team_id.to_string().into(),
                text: language
                    .fill(
                        key!("teams.invitedTo"),
                        &[
                            ("team", &invitation.team_name),
                            ("role", role_text(language, invitation.role)),
                        ],
                    )
                    .into(),
            }
        })));
        model.set_loading(state.me.is_some() && state.teams.is_none());
        model.set_load_failed(is_failed(state.teams_status.as_ref()));
        model.set_busy(state.busy);
        model.set_note(match state.note {
            Note::None => TeamNote::None,
            Note::Failed => TeamNote::Failed,
            Note::LastAdmin => TeamNote::LastAdmin,
            Note::Name => TeamNote::Name,
            Note::InviteSent => TeamNote::InviteSent,
        });
        model.set_created(state.created);
        show_settings(&model, &state, language);
    }
}

/// A team's page: shown only to its admins and managers (`TK5`).
fn show_settings(model: &TeamsPage<'_>, state: &State, language: Language) {
    let manages = state
        .detail
        .as_ref()
        .filter(|detail| teams::can_manage(detail.team.role));
    let loading =
        state.team.is_some() && state.detail.is_none() && !is_failed(state.detail_status.as_ref());
    model.set_settings_loading(loading);
    model.set_no_access(state.team.is_some() && !loading && manages.is_none());
    let Some((detail, team)) = manages.zip(state.team) else {
        model.set_team_name(SharedString::new());
        model.set_members(rows(std::iter::empty()));
        model.set_matrix(rows(std::iter::empty()));
        model.set_tags(rows(std::iter::empty()));
        model.set_notebooks(rows(std::iter::empty()));
        return;
    };
    let actor = detail.team.role;
    let admin = actor == TeamRole::Admin;
    model.set_team_name(detail.team.name.as_str().into());
    model.set_team_color(color(&detail.team.color));
    model.set_my_role(role_text(language, actor).into());
    model.set_admin(admin);
    model.set_members(rows(detail.members.iter().map(|member| {
        let you = Some(member.user_id) == state.me;
        MemberLine {
            id: member.user_id.to_string().into(),
            name: if you {
                language.fill(key!("members.you"), &[("name", &member.display_name)])
            } else {
                member.display_name.clone()
            }
            .into(),
            role: if member.active {
                role_text(language, member.role)
            } else {
                language.text(key!("teams.invited"))
            }
            .into(),
            role_index: if member.active {
                teams::ROLES
                    .iter()
                    .position(|role| *role == member.role)
                    .and_then(|at| i32::try_from(at).ok())
                    .unwrap_or(-1)
            } else {
                -1
            },
            can_change: admin && member.active,
            removable: !you && teams::may_remove(actor, member.role),
        }
    })));
    model.set_roles(rows(
        teams::ROLES
            .iter()
            .map(|role| tab(role_text(language, *role))),
    ));
    model.set_invite_roles(rows(
        teams::invitable(actor)
            .into_iter()
            .map(|role| tab(role_text(language, role))),
    ));
    let shown = state.draft.as_ref().or(state.matrix.as_deref());
    model.set_matrix_loading(shown.is_none() && !is_failed(state.matrix_status.as_ref()));
    model.set_matrix_dirty(state.draft.is_some());
    model.set_matrix(rows(
        shown
            .map(|matrix| teams::editable(matrix).cloned().collect::<Vec<_>>())
            .unwrap_or_default()
            .into_iter()
            .map(|row| MatrixLine {
                role: teams::role_name(row.role).into(),
                name: role_text(language, row.role).into(),
                item: rows(teams::ITEM_PERMISSIONS.into_iter().map(|permission| {
                    cell(
                        language,
                        Permission::Item(permission),
                        row.item.contains(&permission),
                    )
                })),
                team: rows(teams::TEAM_PERMISSIONS.into_iter().map(|permission| {
                    cell(
                        language,
                        Permission::Team(permission),
                        row.team.contains(&permission),
                    )
                })),
            }),
    ));
    let tags = state.tags.as_deref().map_or(&[][..], Vec::as_slice);
    model.set_tags(rows(teams::tags(tags, team).map(|tag| TeamTagLine {
        id: tag.id.to_string().into(),
        name: tag.name.as_str().into(),
    })));
    let notebooks = state.notebooks.as_deref().map_or(&[][..], Vec::as_slice);
    model.set_notebooks(rows(teams::notebooks(notebooks, team).map(|notebook| {
        let mode = notebook.item.team_visibility.unwrap_or_default();
        TeamNotebookLine {
            title: notebook.item.title.as_str().into(),
            visibility: text_of(
                language,
                &format!("teams.visibility.{}", teams::visibility_name(mode)),
            )
            .into(),
        }
    })));
}

fn settled(state: &mut State, kind: Kind, answer: Result<(), &ApiError>) {
    state.busy = false;
    match answer {
        Ok(()) => match kind {
            Kind::Create => state.created += 1,
            Kind::Invite => {
                state.created += 1;
                state.note = Note::InviteSent;
            }
            Kind::Matrix => state.draft = None,
            Kind::Membership | Kind::Other => {}
        },
        Err(error) => {
            state.note = match teams::refused(error, kind == Kind::Invite) {
                Refused::Name => Note::Name,
                Refused::LastAdmin if kind == Kind::Membership => Note::LastAdmin,
                Refused::LastAdmin | Refused::Failed => Note::Failed,
            };
        }
    }
}

fn role_text(language: Language, role: TeamRole) -> &'static str {
    text_of(language, &format!("teams.roles.{}", teams::role_name(role)))
}

fn cell(language: Language, permission: Permission, on: bool) -> PermissionCell {
    let key = permission.key();
    PermissionCell {
        name: text_of(language, &format!("teams.{key}")).into(),
        key: key.into(),
        on,
    }
}

fn text_of(language: Language, key: &str) -> &'static str {
    Key::find(key).map_or("", |key| language.text(key))
}

fn tab(text: &str) -> TabItem {
    TabItem {
        text: text.into(),
        ..TabItem::default()
    }
}

/// A team's color; grey if it cannot be read.
fn color(code: &str) -> Color {
    let [red, green, blue] = colors::channels(code).unwrap_or([0x8a, 0x84, 0x7a]);
    Color::from_rgb_u8(red, green, blue)
}

fn at<T: Copy>(all: &[T], index: i32) -> Option<T> {
    usize::try_from(index)
        .ok()
        .and_then(|at| all.get(at).copied())
}

fn is_failed(status: Option<&Status>) -> bool {
    matches!(status, Some(Status::Failed(_)))
}

fn rows<T: Clone + 'static>(rows: impl Iterator<Item = T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(rows.collect::<Vec<_>>()))
}

#[cfg(test)]
mod tests;
