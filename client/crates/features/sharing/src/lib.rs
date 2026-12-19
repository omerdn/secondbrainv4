//! An object's people and sharing (PRD `V1`–`V13`, `UX5`, `UX12`, `UX13`, T8.4.6): its members and
//! invitations, handing it to a member (ADR-0029), its links, its activity and why the caller sees
//! it. The window is `ui/slint/features/sharing`.
//!
//! What the caller may do comes from the server: the members' `can_manage`, the permissions of the
//! access explanation and who owns the object. Before anything that widens who sees what, the
//! server is asked who would gain access, and the window asks the caller when anyone would (`V7`).
//! Links whose other end the caller cannot see never reach the client (`V9`).
//!
//! Requests run on the tokio runtime given to [`SharingPanel::attach`]; the window only waits for
//! their answers. Every change is sent through a [`Submission`] of its own, so that pressing again
//! after a lost answer cannot apply it twice.

mod preview;

use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;

use chrono::Local;
use client_core::api::{Api, ApiError, Change, Failure, Nothing, Submission};
use client_core::contracts::access::{
    AccessPreview, Explanation, MemberRole as PreviewRole, Permission, PreviewRequest,
    PreviewVisibility, Reason,
};
use client_core::contracts::error::FieldErrorCode;
use client_core::contracts::identity::CurrentUser;
use client_core::contracts::items::{
    Activity, ActivityKind, CreateInvitationRequest, InvitationRole, Item, ItemLink, ItemMembers,
    LinkDirection, MemberRole, Owner, SetTeamVisibilityRequest, TeamVisibilityMode,
    TransferOwnershipRequest,
};
use client_core::contracts::page::Page;
use client_core::contracts::social::Friend;
use client_core::contracts::teams::TeamRole;
use client_core::i18n::Localization;
use client_core::teams;
use client_ui::sharing::{
    ActivityRow, Choice, LinkRow, MemberRow, PendingRow, ReasonRow, Sharing, SharingNote,
    WarnedObject, Warning,
};
use serde::de::DeserializeOwned;
use slint::{ComponentHandle, Global, ModelRc, SharedString, VecModel, Weak};
use tokio::runtime::Handle;
use uuid::Uuid;

/// Kinds an owner can hand to a member (PRD `N5`); a page follows its notebook.
const TRANSFERABLE: [&str; 5] = ["task", "routine", "goal", "tracker", "notebook"];

/// What the window needs from the app around it.
pub struct Surroundings {
    pub api: Api,
    pub runtime: Handle,
    pub localization: Localization,
}

/// The sharing window of an app window. Use it on the interface thread.
pub struct SharingPanel<W: ComponentHandle + 'static> {
    inner: Rc<Inner<W>>,
}

impl<W: ComponentHandle + 'static> Clone for SharingPanel<W> {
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
    item: Option<Uuid>,
    /// Counts the loads, so that an answer to an older one is left.
    load: u64,
    loaded: Option<Loaded>,
    /// Friends who can be invited, in the window's order, and those chosen.
    friends: Vec<Friend>,
    chosen: BTreeSet<Uuid>,
    /// What can be linked, in the window's order.
    candidates: Vec<Item>,
    /// What waits for the warning (`V7`).
    waiting: Option<Action>,
    /// The member the caller is about to make the owner.
    heir: Option<Uuid>,
    submissions: HashMap<String, Submission>,
}

/// The object as the server answered, all at once.
struct Loaded {
    me: Uuid,
    item: Item,
    members: ItemMembers,
    links: Vec<ItemLink>,
    explanation: Explanation,
}

#[derive(Clone)]
enum Action {
    Invite {
        role: InvitationRole,
        friends: Vec<Friend>,
    },
    Link {
        target: Item,
    },
    /// Who in the team sees a team object (`V12`).
    Visibility(TeamVisibilityMode),
}

impl Loaded {
    fn may(&self, permission: Permission) -> bool {
        self.explanation.permissions.contains(&permission)
    }

    fn in_trash(&self) -> bool {
        self.item.deleted_at.is_some()
    }

    /// Whether the caller can hand the object to a member (ADR-0029): their own personal object
    /// of a kind that moves, not in the trash.
    fn can_transfer(&self) -> bool {
        self.item.owner == Owner::User { user_id: self.me }
            && !self.in_trash()
            && TRANSFERABLE.contains(&self.item.kind.as_str())
            && self.may(Permission::Manage)
    }

    fn roles(&self) -> Vec<InvitationRole> {
        roles_for(&self.item.kind)
    }

    fn can_invite(&self) -> bool {
        self.members.can_manage && !self.in_trash() && !self.roles().is_empty()
    }

    fn is_team(&self) -> bool {
        matches!(self.item.owner, Owner::Team { .. })
    }

    fn can_set_visibility(&self) -> bool {
        self.is_team() && self.may(Permission::Manage) && !self.in_trash()
    }

    fn can_link(&self) -> bool {
        self.may(Permission::Link) && !self.in_trash() && !link_targets(&self.item.kind).is_empty()
    }
}

/// The roles a friend can be invited with: notebooks and pages have editors and viewers (`Y7`).
fn roles_for(kind: &str) -> Vec<InvitationRole> {
    match kind {
        "notebook" | "page" => vec![InvitationRole::Editor, InvitationRole::Viewer],
        "task" | "routine" | "goal" | "tracker" => {
            vec![InvitationRole::Assignee, InvitationRole::Watcher]
        }
        _ => Vec::new(),
    }
}

/// What an object of `kind` links to from here (`B1`): a page to tasks, routines, goals and
/// trackers; a task, routine or tracker to a goal (`D8`). A routine's trackers are set by the
/// routine itself (`R14`).
fn link_targets(kind: &str) -> &'static [&'static str] {
    match kind {
        "page" => &["task", "routine", "goal", "tracker"],
        "task" | "routine" | "tracker" => &["goal"],
        _ => &[],
    }
}

fn role_key(role: InvitationRole) -> &'static str {
    match role {
        InvitationRole::Assignee => "assignee",
        InvitationRole::Watcher => "watcher",
        InvitationRole::Editor => "editor",
        InvitationRole::Viewer => "viewer",
    }
}

fn preview_role(role: InvitationRole) -> PreviewRole {
    match role {
        InvitationRole::Assignee => PreviewRole::Assignee,
        InvitationRole::Watcher => PreviewRole::Watcher,
        InvitationRole::Editor => PreviewRole::Editor,
        InvitationRole::Viewer => PreviewRole::Viewer,
    }
}

fn activity_key(kind: ActivityKind) -> Option<&'static str> {
    Some(match kind {
        ActivityKind::Created => "created",
        ActivityKind::Completed => "completed",
        ActivityKind::Assigned => "assigned",
        ActivityKind::Shared => "shared",
        ActivityKind::Linked => "linked",
        ActivityKind::Unlinked => "unlinked",
        ActivityKind::Recorded => "recorded",
        ActivityKind::OwnerChanged => "owner_changed",
        // From a newer server: left out.
        ActivityKind::Unknown => return None,
    })
}

fn permission_key(permission: Permission) -> Option<&'static str> {
    Some(match permission {
        Permission::View => "view",
        Permission::Edit => "edit",
        Permission::Share => "share",
        Permission::Link => "link",
        Permission::Manage => "manage",
        Permission::Delete => "delete",
        Permission::Unknown => return None,
    })
}

fn team_role_key(role: TeamRole) -> &'static str {
    match role {
        TeamRole::Admin => "admin",
        TeamRole::Manager => "manager",
        TeamRole::Member => "member",
        _ => "guest",
    }
}

/// What a refused change says.
fn note(error: &ApiError) -> SharingNote {
    if error.failure == Failure::Network {
        return SharingNote::Network;
    }
    match error.field("item_id").map(|field| field.code) {
        Some(FieldErrorCode::NotGoalManager) => SharingNote::NotGoalManager,
        Some(FieldErrorCode::OutsideGoal) => SharingNote::OutsideGoal,
        Some(FieldErrorCode::MembersDiffer) => SharingNote::MembersDiffer,
        _ => SharingNote::Failed,
    }
}

fn at<T: Clone>(all: &[T], index: i32) -> Option<T> {
    usize::try_from(index)
        .ok()
        .and_then(|index| all.get(index).cloned())
}

impl<W> SharingPanel<W>
where
    W: ComponentHandle + 'static,
    for<'a> Sharing<'a>: Global<'a, W>,
{
    /// Connects the sharing window of `window`.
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
        let model = window.global::<Sharing<'_>>();
        let on = with.clone();
        model.on_opened(move || on(&|panel| panel.load()));
        let on = with.clone();
        model.on_retry(move || on(&|panel| panel.load()));
        let on = with.clone();
        model.on_friend_toggled(move |index, chosen| on(&|panel| panel.toggle(index, chosen)));
        let on = with.clone();
        model.on_invite(move |role| on(&|panel| panel.invite(role)));
        let on = with.clone();
        model.on_link_to(move |index| on(&|panel| panel.link_to(index)));
        let on = with.clone();
        model.on_warning_confirmed(move || on(&|panel| panel.confirmed()));
        let on = with.clone();
        model.on_warning_cancelled(move || on(&|panel| panel.cancelled()));
        let on = with.clone();
        model.on_warning_retry(move || on(&|panel| panel.preview()));
        let on = with.clone();
        model.on_remove(move |index| on(&|panel| panel.remove(index)));
        let on = with.clone();
        model.on_make_owner(move |index| on(&|panel| panel.make_owner(index)));
        let on = with.clone();
        model.on_transfer_confirmed(move || on(&|panel| panel.transfer()));
        let on = with.clone();
        model.on_visibility_chosen(move |index| on(&|panel| panel.choose_visibility(index)));
        model.on_unlink(move |index| with(&|panel| panel.unlink(index)));
        panel
    }

    /// Opens the window on the object `item`.
    pub fn open(&self, item: Uuid) {
        self.inner.state.borrow_mut().item = Some(item);
        self.show(|model| {
            model.set_open(true);
        });
    }

    fn show(&self, set: impl FnOnce(&Sharing<'_>)) {
        if let Some(window) = self.inner.window.upgrade() {
            set(&window.global::<Sharing<'_>>());
        }
    }

    fn item(&self) -> Option<Uuid> {
        self.inner.state.borrow().item
    }

    /// Everything about the object, from the server.
    fn load(&self) {
        let Some(item) = self.item() else {
            return;
        };
        let load = {
            let mut state = self.inner.state.borrow_mut();
            state.load += 1;
            state.load
        };
        self.show(|model| {
            model.set_loading(true);
            model.set_note(SharingNote::None);
        });
        let api = self.inner.around.api.clone();
        let task = self.inner.around.runtime.spawn(async move {
            let (found, members, links, activity, explanation) = (
                format!("/items/{item}"),
                format!("/items/{item}/members"),
                format!("/items/{item}/links"),
                format!("/items/{item}/activity"),
                format!("/access/items/{item}/explanation"),
            );
            let (me, found, members, links, activity, explanation) = tokio::join!(
                api.get::<CurrentUser>("/me", &[]),
                api.get::<Item>(&found, &[]),
                api.get::<ItemMembers>(&members, &[]),
                api.get::<Vec<ItemLink>>(&links, &[]),
                api.get::<Page<Activity>>(&activity, &[]),
                api.get::<Explanation>(&explanation, &[]),
            );
            let loaded = Loaded {
                me: me?.id.into(),
                item: found?,
                members: members?,
                links: links?,
                explanation: explanation?,
            };
            let friends = if loaded.can_invite() {
                api.get::<Vec<Friend>>("/friends", &[]).await?
            } else {
                Vec::new()
            };
            let candidates = if loaded.can_link() {
                api.get::<Vec<Item>>("/items", &[("state", "active")])
                    .await?
            } else {
                Vec::new()
            };
            // The activity is not needed for the rest.
            let activity = activity.map(|page| page.items).unwrap_or_default();
            Ok::<_, ApiError>((loaded, activity, friends, candidates))
        });
        self.wait(task, move |panel, answer| {
            if panel.inner.state.borrow().load != load {
                return;
            }
            match answer {
                Ok((loaded, activity, friends, candidates)) => {
                    panel.loaded(loaded, &activity, friends, candidates);
                }
                Err(error) => {
                    tracing::warn!("an object's sharing could not be read");
                    panel.show(|model| {
                        model.set_loading(false);
                        model.set_note(if error.failure == Failure::Network {
                            SharingNote::Network
                        } else {
                            SharingNote::LoadFailed
                        });
                    });
                }
            }
        });
    }

    fn loaded(
        &self,
        loaded: Loaded,
        activity: &[Activity],
        friends: Vec<Friend>,
        candidates: Vec<Item>,
    ) {
        let locale = self.inner.around.localization.current();
        let names: HashMap<Uuid, String> = loaded
            .members
            .members
            .iter()
            .map(|member| (member.user_id, member.display_name.clone()))
            .collect();
        let taken: BTreeSet<Uuid> = loaded
            .members
            .members
            .iter()
            .map(|member| member.user_id)
            .chain(loaded.members.pending.iter().map(|pending| pending.user_id))
            .collect();
        let friends: Vec<Friend> = friends
            .into_iter()
            .filter(|friend| !taken.contains(&friend.user_id))
            .collect();
        let targets = link_targets(&loaded.item.kind);
        let linked: BTreeSet<Uuid> = loaded.links.iter().map(|link| link.item.id).collect();
        let candidates: Vec<Item> = candidates
            .into_iter()
            .filter(|candidate| {
                candidate.id != loaded.item.id
                    && !linked.contains(&candidate.id)
                    && targets.contains(&candidate.kind.as_str())
            })
            .collect();

        let can_transfer = loaded.can_transfer();
        let members: Vec<MemberRow> = loaded
            .members
            .members
            .iter()
            .map(|member| {
                let has = |role: MemberRole| member.roles.contains(&role);
                let owner = has(MemberRole::Owner);
                let you = member.user_id == loaded.me;
                MemberRow {
                    name: member.display_name.as_str().into(),
                    you,
                    owner,
                    assignee: has(MemberRole::Assignee),
                    editor: has(MemberRole::Editor),
                    watcher: has(MemberRole::Watcher),
                    viewer: has(MemberRole::Viewer),
                    via_goal: member.via_goal,
                    removable: !owner && !member.via_goal && (loaded.members.can_manage || you),
                    heir: can_transfer && !owner && !you,
                }
            })
            .collect();
        let pending: Vec<PendingRow> = loaded
            .members
            .pending
            .iter()
            .map(|pending| PendingRow {
                name: pending.display_name.as_str().into(),
                role: role_key(pending.role).into(),
            })
            .collect();
        let may_unlink = loaded.may(Permission::Link) && !loaded.in_trash();
        let links: Vec<LinkRow> = loaded
            .links
            .iter()
            .map(|link| LinkRow {
                kind: link.item.kind.as_str().into(),
                title: link.item.title.as_str().into(),
                removable: may_unlink,
            })
            .collect();
        let activity: Vec<ActivityRow> = activity
            .iter()
            .filter_map(|event| {
                Some(ActivityRow {
                    kind: activity_key(event.kind)?.into(),
                    who: event
                        .actor_id
                        .and_then(|actor| names.get(&actor))
                        .map(String::as_str)
                        .unwrap_or_default()
                        .into(),
                    you: event.actor_id == Some(loaded.me),
                    title: event.item_title.as_str().into(),
                    when: locale
                        .moment(&event.created_at.with_timezone(&Local))
                        .into(),
                })
            })
            .collect();
        let titles: HashMap<Uuid, &str> = loaded
            .links
            .iter()
            .map(|link| (link.item.id, link.item.title.as_str()))
            .collect();
        let reasons: Vec<ReasonRow> = loaded
            .explanation
            .reasons
            .iter()
            .filter_map(|reason| {
                let (kind, role, title) = match reason {
                    Reason::Owner => ("owner", "", ""),
                    Reason::Assignee => ("assignee", "", ""),
                    Reason::Watcher => ("watcher", "", ""),
                    Reason::Editor => ("editor", "", ""),
                    Reason::Viewer => ("viewer", "", ""),
                    Reason::TeamRole { role, .. } => ("team_role", team_role_key(*role), ""),
                    Reason::Notebook { .. } => ("notebook", "", ""),
                    Reason::Linked { item_id } => (
                        "linked",
                        "",
                        titles.get(item_id).copied().unwrap_or_default(),
                    ),
                    Reason::Unknown => return None,
                };
                Some(ReasonRow {
                    kind: kind.into(),
                    role: role.into(),
                    title: title.into(),
                })
            })
            .collect();
        let permissions: Vec<SharedString> = loaded
            .explanation
            .permissions
            .iter()
            .filter_map(|permission| permission_key(*permission).map(SharedString::from))
            .collect();
        let roles: Vec<SharedString> = loaded
            .roles()
            .into_iter()
            .map(|role| role_key(role).into())
            .collect();
        let friend_choices = choices_of_friends(&friends, &BTreeSet::new());
        let link_choices: Vec<Choice> = candidates
            .iter()
            .map(|candidate| Choice {
                text: candidate.title.as_str().into(),
                detail: SharedString::default(),
                ..Choice::default()
            })
            .collect();
        let synced = loaded
            .members
            .synced_with
            .iter()
            .map(|synced| synced.title.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        let title = loaded.item.title.clone();
        let can_invite = loaded.can_invite();
        let can_link = loaded.can_link();
        let visibility = match (
            loaded.is_team(),
            loaded.item.team_visibility.unwrap_or_default(),
        ) {
            (false, _) => -1,
            (true, TeamVisibilityMode::All) => 0,
            (true, TeamVisibilityMode::Assignees) => 1,
        };
        let can_set_visibility = loaded.can_set_visibility();
        {
            let mut state = self.inner.state.borrow_mut();
            state.loaded = Some(loaded);
            state.friends = friends;
            state.chosen.clear();
            state.candidates = candidates;
        }
        self.show(|model| {
            model.set_loading(false);
            model.set_title(title.as_str().into());
            model.set_members(model_of(members));
            model.set_pending(model_of(pending));
            model.set_synced_with(synced.as_str().into());
            model.set_can_invite(can_invite);
            model.set_roles(model_of(roles));
            model.set_friends(model_of(friend_choices));
            model.set_links(model_of(links));
            model.set_can_link(can_link);
            model.set_visibility(visibility);
            model.set_can_set_visibility(can_set_visibility);
            model.set_link_choices(model_of(link_choices));
            model.set_activity(model_of(activity));
            model.set_reasons(model_of(reasons));
            model.set_permissions(model_of(permissions));
        });
    }

    fn toggle(&self, index: i32, chosen: bool) {
        let choices = {
            let mut state = self.inner.state.borrow_mut();
            let Some(friend) = at(&state.friends, index) else {
                return;
            };
            if chosen {
                state.chosen.insert(friend.user_id);
            } else {
                state.chosen.remove(&friend.user_id);
            }
            choices_of_friends(&state.friends, &state.chosen)
        };
        self.show(|model| model.set_friends(model_of(choices)));
    }

    /// The chosen friends, each with `role`: one warning and one approval for all (`UX13`).
    fn invite(&self, role: i32) {
        let action = {
            let state = self.inner.state.borrow();
            let Some(loaded) = &state.loaded else {
                return;
            };
            let Some(role) = at(&loaded.roles(), role) else {
                return;
            };
            let friends: Vec<Friend> = state
                .friends
                .iter()
                .filter(|friend| state.chosen.contains(&friend.user_id))
                .cloned()
                .collect();
            if friends.is_empty() {
                return;
            }
            Action::Invite { role, friends }
        };
        self.inner.state.borrow_mut().waiting = Some(action);
        self.preview();
    }

    fn link_to(&self, index: i32) {
        let target = at(&self.inner.state.borrow().candidates, index);
        let Some(target) = target else {
            return;
        };
        self.inner.state.borrow_mut().waiting = Some(Action::Link { target });
        self.preview();
    }

    /// The requests that ask the server who would gain access with the waiting action.
    fn requests(&self) -> Option<(Vec<PreviewRequest>, HashMap<Uuid, String>)> {
        let state = self.inner.state.borrow();
        let loaded = state.loaded.as_ref()?;
        let source = loaded.item.id;
        match state.waiting.as_ref()? {
            Action::Invite { role, friends } => Some((
                friends
                    .iter()
                    .map(|friend| PreviewRequest::AddMember {
                        item_id: source,
                        user_id: friend.user_id,
                        role: preview_role(*role),
                    })
                    .collect(),
                friends
                    .iter()
                    .map(|friend| (friend.user_id, friend.display_name.clone()))
                    .collect(),
            )),
            Action::Visibility(mode) => Some((
                vec![PreviewRequest::SetVisibility {
                    item_id: source,
                    visibility: match mode {
                        TeamVisibilityMode::All => PreviewVisibility::All,
                        TeamVisibilityMode::Assignees => PreviewVisibility::Assignees,
                    },
                }],
                HashMap::new(),
            )),
            Action::Link { target } => Some((
                vec![if loaded.item.kind == "page" {
                    PreviewRequest::Link {
                        page_id: source,
                        item_id: target.id,
                    }
                } else {
                    PreviewRequest::GoalLink {
                        goal_id: target.id,
                        item_id: source,
                    }
                }],
                HashMap::new(),
            )),
        }
    }

    /// Asks who would gain access; the action runs at once when nobody would (`V7`).
    fn preview(&self) {
        let Some((requests, known)) = self.requests() else {
            return;
        };
        let action = match self.inner.state.borrow().waiting {
            Some(Action::Link { .. }) => "link",
            Some(Action::Visibility(_)) => "visibility",
            _ => "invite",
        };
        self.show(|model| {
            model.set_note(SharingNote::None);
            model.set_warning(Warning::Checking);
            model.set_warned_action(action.into());
        });
        let api = self.inner.around.api.clone();
        let task = self.inner.around.runtime.spawn(async move {
            let mut answers = Vec::with_capacity(requests.len());
            for request in requests {
                // It changes nothing, so each is asked anew.
                let mut submission = Submission::default();
                let change = Change::post("/access/preview").json(&request);
                answers.push(api.submit::<AccessPreview>(&mut submission, change).await?);
            }
            Ok::<_, ApiError>(preview::merge(&answers))
        });
        self.wait(task, move |panel, answer| match answer {
            Ok(preview) if preview::nothing_to_warn(&preview) => panel.confirmed(),
            Ok(preview) => {
                let name = |id: &Uuid, shown: &Option<String>| -> SharedString {
                    shown
                        .clone()
                        .or_else(|| known.get(id).cloned())
                        .unwrap_or_default()
                        .into()
                };
                let people: Vec<SharedString> = preview
                    .people
                    .iter()
                    .map(|person| name(&person.id, &person.display_name))
                    .collect();
                let objects: Vec<WarnedObject> = preview
                    .items
                    .iter()
                    .map(|object| WarnedObject {
                        kind: object.kind.as_str().into(),
                        title: object.title.as_str().into(),
                    })
                    .collect();
                let not_seeing: Vec<SharedString> = preview
                    .not_seeing
                    .iter()
                    .map(|person| name(&person.id, &person.display_name))
                    .collect();
                panel.show(|model| {
                    model.set_warned_people(model_of(people));
                    model.set_warned_objects(model_of(objects));
                    model.set_not_seeing(model_of(not_seeing));
                    model.set_warning(Warning::Shown);
                });
            }
            Err(error) if error.status == Some(422) => {
                // The goal's rules refuse the link before anyone is asked (`D8`).
                panel.inner.state.borrow_mut().waiting = None;
                panel.show(|model| {
                    model.set_warning(Warning::None);
                    model.set_note(note(&error));
                });
            }
            Err(_) => panel.show(|model| model.set_warning(Warning::Failed)),
        });
    }

    fn cancelled(&self) {
        self.inner.state.borrow_mut().waiting = None;
        self.show(|model| model.set_warning(Warning::None));
    }

    /// The waiting action, once it was shown or there was nothing to show.
    fn confirmed(&self) {
        let (action, item, kind) = {
            let state = self.inner.state.borrow();
            let (Some(action), Some(loaded)) = (state.waiting.clone(), state.loaded.as_ref())
            else {
                return;
            };
            (action, loaded.item.id, loaded.item.kind.clone())
        };
        self.show(|model| model.set_busy(true));
        match action {
            Action::Invite { role, friends } => {
                let changes = friends
                    .iter()
                    .map(|friend| {
                        (
                            format!("invite-{}", friend.user_id),
                            Change::post(format!("/items/{item}/invitations")).json(
                                &CreateInvitationRequest {
                                    to_user: friend.user_id,
                                    role,
                                },
                            ),
                        )
                    })
                    .collect();
                self.send_all(changes);
            }
            Action::Link { target } => {
                let change = if kind == "page" {
                    Change::put(format!("/items/{item}/links/{}", target.id))
                } else {
                    Change::put(format!("/goals/{}/links/{item}", target.id))
                };
                self.send_all(vec![(format!("link-{}", target.id), change)]);
            }
            Action::Visibility(visibility) => {
                let change = Change::put(format!("/items/{item}/visibility"))
                    .json(&SetTeamVisibilityRequest { visibility });
                self.send_all(vec![(
                    format!("visibility-{}", teams::visibility_name(visibility)),
                    change,
                )]);
            }
        }
    }

    /// Who in the team sees the object (`V12`): narrowing applies at once, widening asks first
    /// who would gain access (`V7`).
    fn choose_visibility(&self, index: i32) {
        let mode = match index {
            0 => TeamVisibilityMode::All,
            1 => TeamVisibilityMode::Assignees,
            _ => return,
        };
        let current = {
            let state = self.inner.state.borrow();
            let Some(loaded) = &state.loaded else {
                return;
            };
            if !loaded.can_set_visibility() {
                return;
            }
            loaded.item.team_visibility.unwrap_or_default()
        };
        if mode == current {
            return;
        }
        self.inner.state.borrow_mut().waiting = Some(Action::Visibility(mode));
        if teams::widens(current, mode) {
            self.preview();
        } else {
            self.confirmed();
        }
    }

    fn remove(&self, index: i32) {
        let (item, member, me) = {
            let state = self.inner.state.borrow();
            let Some(loaded) = &state.loaded else {
                return;
            };
            let Some(member) = at(&loaded.members.members, index) else {
                return;
            };
            (loaded.item.id, member.user_id, loaded.me)
        };
        self.show(|model| {
            model.set_busy(true);
            model.set_note(SharingNote::None);
        });
        let leaving = member == me;
        self.send(
            format!("remove-{member}"),
            Change::delete(format!("/items/{item}/members/{member}")),
            move |panel, answer: Result<Nothing, ApiError>| {
                panel.show(|model| model.set_busy(false));
                match answer {
                    // Who left sees nothing of it any more.
                    Ok(_) if leaving => panel.show(|model| model.set_open(false)),
                    Ok(_) => panel.load(),
                    Err(error) => panel.show(|model| model.set_note(note(&error))),
                }
            },
        );
    }

    fn make_owner(&self, index: i32) {
        let member = {
            let state = self.inner.state.borrow();
            state
                .loaded
                .as_ref()
                .and_then(|loaded| at(&loaded.members.members, index))
        };
        let Some(member) = member else {
            return;
        };
        self.inner.state.borrow_mut().heir = Some(member.user_id);
        self.show(|model| {
            model.set_heir_name(member.display_name.as_str().into());
            model.set_asking_transfer(true);
        });
    }

    /// Hands the object to the chosen member (ADR-0029); no approval is waited for.
    fn transfer(&self) {
        let (item, heir) = {
            let state = self.inner.state.borrow();
            let (Some(loaded), Some(heir)) = (&state.loaded, state.heir) else {
                return;
            };
            (loaded.item.id, heir)
        };
        self.show(|model| {
            model.set_busy(true);
            model.set_note(SharingNote::None);
        });
        self.send(
            format!("owner-{heir}"),
            Change::put(format!("/items/{item}/owner"))
                .json(&TransferOwnershipRequest { user_id: heir }),
            |panel, answer: Result<Nothing, ApiError>| {
                panel.inner.state.borrow_mut().heir = None;
                panel.show(|model| {
                    model.set_busy(false);
                    model.set_asking_transfer(false);
                });
                match answer {
                    Ok(_) => panel.load(),
                    Err(error) => panel.show(|model| model.set_note(note(&error))),
                }
            },
        );
    }

    fn unlink(&self, index: i32) {
        let change = {
            let state = self.inner.state.borrow();
            let Some(loaded) = &state.loaded else {
                return;
            };
            let Some(link) = at(&loaded.links, index) else {
                return;
            };
            Some(unlink_change(&loaded.item, &link))
        };
        let Some((key, change)) = change else {
            return;
        };
        self.show(|model| {
            model.set_busy(true);
            model.set_note(SharingNote::None);
        });
        self.send(key, change, |panel, answer: Result<Nothing, ApiError>| {
            panel.show(|model| model.set_busy(false));
            match answer {
                Ok(_) => panel.load(),
                Err(error) => panel.show(|model| model.set_note(note(&error))),
            }
        });
    }

    /// Sends the changes one after another, then reads the object again.
    fn send_all(&self, changes: Vec<(String, Change)>) {
        let api = self.inner.around.api.clone();
        let mut submissions: Vec<(String, Submission, Change)> = {
            let mut state = self.inner.state.borrow_mut();
            changes
                .into_iter()
                .map(|(key, change)| {
                    let submission = state.submissions.remove(&key).unwrap_or_default();
                    (key, submission, change)
                })
                .collect()
        };
        let task = self.inner.around.runtime.spawn(async move {
            let mut failed = None;
            let mut kept = Vec::with_capacity(submissions.len());
            for (key, mut submission, change) in submissions.drain(..) {
                // Some may go through; the first refusal says why.
                if let Err(error) = api.submit::<Nothing>(&mut submission, change).await {
                    failed.get_or_insert(error);
                }
                kept.push((key, submission));
            }
            (kept, failed)
        });
        self.wait(task, |panel, (kept, failed)| {
            {
                let mut state = panel.inner.state.borrow_mut();
                for (key, submission) in kept {
                    state.submissions.insert(key, submission);
                }
                state.waiting = None;
            }
            panel.show(|model| {
                model.set_busy(false);
                model.set_warning(Warning::None);
                if let Some(error) = &failed {
                    model.set_note(note(error));
                }
            });
            panel.load();
        });
    }

    fn send<T>(
        &self,
        key: String,
        change: Change,
        then: impl FnOnce(&Self, Result<T, ApiError>) + 'static,
    ) where
        T: DeserializeOwned + Send + 'static,
    {
        let api = self.inner.around.api.clone();
        let mut submission = self
            .inner
            .state
            .borrow_mut()
            .submissions
            .remove(&key)
            .unwrap_or_default();
        let task = self.inner.around.runtime.spawn(async move {
            let result = api.submit::<T>(&mut submission, change).await;
            (submission, result)
        });
        self.wait(task, move |panel, (submission, result)| {
            panel
                .inner
                .state
                .borrow_mut()
                .submissions
                .insert(key, submission);
            then(panel, result);
        });
    }

    /// Waits on the interface thread for what runs on the runtime.
    fn wait<T: Send + 'static>(
        &self,
        task: tokio::task::JoinHandle<T>,
        then: impl FnOnce(&Self, T) + 'static,
    ) {
        let weak = Rc::downgrade(&self.inner);
        let spawned = slint::spawn_local(async move {
            let Ok(answer) = task.await else {
                return;
            };
            if let Some(inner) = weak.upgrade() {
                then(&Self { inner }, answer);
            }
        });
        if let Err(error) = spawned {
            tracing::error!(%error, "a sharing request could not wait for its answer");
        }
    }
}

/// How a link is taken away: a goal's links through the goal (`D8`), the others from the end that
/// made them.
fn unlink_change(item: &Item, link: &ItemLink) -> (String, Change) {
    let other = &link.item;
    let key = format!("unlink-{}", other.id);
    let change = if other.kind == "goal" && item.kind != "page" {
        Change::delete(format!("/goals/{}/links/{}", other.id, item.id))
    } else if item.kind == "goal" && other.kind != "page" {
        Change::delete(format!("/goals/{}/links/{}", item.id, other.id))
    } else if link.direction == LinkDirection::Outgoing {
        Change::delete(format!("/items/{}/links/{}", item.id, other.id))
    } else {
        Change::delete(format!("/items/{}/links/{}", other.id, item.id))
    };
    (key, change)
}

fn choices_of_friends(friends: &[Friend], chosen: &BTreeSet<Uuid>) -> Vec<Choice> {
    friends
        .iter()
        .map(|friend| Choice {
            text: friend.display_name.as_str().into(),
            chosen: chosen.contains(&friend.user_id),
            ..Choice::default()
        })
        .collect()
}

fn model_of<T: Clone + 'static>(rows: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(rows))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notebooks_and_pages_have_editors_and_the_rest_assignees() {
        assert_eq!(
            roles_for("page"),
            [InvitationRole::Editor, InvitationRole::Viewer]
        );
        assert_eq!(
            roles_for("goal"),
            [InvitationRole::Assignee, InvitationRole::Watcher]
        );
        assert!(roles_for("module:budget").is_empty());
    }

    #[test]
    fn b1_says_what_links_to_what() {
        assert_eq!(link_targets("page"), ["task", "routine", "goal", "tracker"]);
        assert_eq!(link_targets("routine"), ["goal"]);
        assert!(link_targets("goal").is_empty());
        assert!(link_targets("notebook").is_empty());
    }
}
