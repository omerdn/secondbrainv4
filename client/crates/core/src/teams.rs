//! Teams (PRD `TK1`–`TK5`, `TK7`, `V12`, T8.7.3): the user's teams and team invitations, a team's
//! members and roles, the role × permission matrix, and who in a team sees a team object.
//!
//! - Joining needs the invited person's yes; until then they are listed as invited and have no
//!   access (`TK2`).
//! - Admins edit the matrix; managers read it; members and guests see no settings at all (`TK3`,
//!   `TK5`). The admin row is not edited: admins may do everything.
//! - Only admins remove admins and managers (`TK7`). The last admin can neither leave nor give up
//!   the role; the server answers 422.
//! - A team object is seen by the whole team or only by its assignees and the roles above
//!   (`V12`). Widening asks first who would gain access (`V7`).

use std::collections::HashMap;

use chrono::{DateTime, Duration, NaiveDate, Utc};
use uuid::Uuid;

use crate::api::ApiError;
use crate::contracts::items::{Activity, ActivityFilter, ActivityKind, TeamVisibilityMode};
use crate::contracts::items::{Owner, Tag};
use crate::contracts::notebooks::NotebookSummary;
use crate::contracts::page::Page;
use crate::contracts::teams::{
    ItemPermission, RoleRights, Team, TeamDetail, TeamInvitation, TeamMatrix, TeamPermission,
    TeamRole,
};
use crate::contracts::today::TeamDashboard;
use crate::i18n::{Key, Language};
use crate::state::{Query, Topic};

/// Colors offered for a new team (`#rrggbb`, lower case as the server stores them).
pub const COLORS: [&str; 6] = [
    "#4f46e5", "#16a34a", "#0ea5e9", "#f97316", "#db2777", "#a855f7",
];

/// In the order they are shown.
pub const ROLES: [TeamRole; 4] = [
    TeamRole::Admin,
    TeamRole::Manager,
    TeamRole::Member,
    TeamRole::Guest,
];

/// What a role may do on the team's objects, in the order they are shown (`TK3`).
pub const ITEM_PERMISSIONS: [ItemPermission; 6] = [
    ItemPermission::View,
    ItemPermission::Edit,
    ItemPermission::Share,
    ItemPermission::Link,
    ItemPermission::Manage,
    ItemPermission::Delete,
];

/// What a role may do in the team (`TK3`).
pub const TEAM_PERMISSIONS: [TeamPermission; 6] = [
    TeamPermission::CreateItems,
    TeamPermission::Assign,
    TeamPermission::InviteMembers,
    TeamPermission::ManageTags,
    TeamPermission::CreateNotebooks,
    TeamPermission::ViewActivity,
];

/// What teams, their members and invitations concern.
pub fn topic() -> Topic {
    Topic::kind("teams")
}

/// The user's teams.
pub fn teams() -> Query<Vec<Team>> {
    Query::new("/teams").about(topic())
}

/// Team tags among the tags the user sees.
pub fn tags(all: &[Tag], team: Uuid) -> impl Iterator<Item = &Tag> {
    all.iter().filter(move |tag| tag.team_id == Some(team))
}

/// Team invitations waiting for the user; they come with a notification.
pub fn invitations() -> Query<Vec<TeamInvitation>> {
    Query::new("/team-invitations")
        .about(topic())
        .about(Topic::Notifications)
}

/// A team with its members; members only, others get 404.
pub fn detail(team: Uuid) -> Query<TeamDetail> {
    Query::new(format!("/teams/{team}")).about(topic())
}

pub fn matrix(team: Uuid) -> Query<TeamMatrix> {
    Query::new(format!("/teams/{team}/matrix")).about(topic())
}

/// Admins and managers run the team and see its settings (`TK5`).
pub fn can_manage(role: TeamRole) -> bool {
    matches!(role, TeamRole::Admin | TeamRole::Manager)
}

/// Whether `actor` may take someone with `role` out of the team (`TK7`): only admins remove admins
/// and managers. The server also checks the "invite members" right.
pub fn may_remove(actor: TeamRole, role: TeamRole) -> bool {
    actor == TeamRole::Admin
        || (actor == TeamRole::Manager && matches!(role, TeamRole::Member | TeamRole::Guest))
}

/// The roles `actor` may invite someone as: only an admin makes admins.
pub fn invitable(actor: TeamRole) -> Vec<TeamRole> {
    ROLES
        .into_iter()
        .filter(|role| actor == TeamRole::Admin || *role != TeamRole::Admin)
        .collect()
}

/// The rows of the matrix that are edited: every role but admin (`TK3`).
pub fn editable(matrix: &TeamMatrix) -> impl Iterator<Item = &RoleRights> {
    matrix
        .roles
        .iter()
        .filter(|row| row.role != TeamRole::Admin)
}

/// `values` with `value` turned on or off, in the order of `all`.
pub fn toggled<T: Copy + PartialEq>(all: &[T], values: &[T], value: T) -> Vec<T> {
    let on = values.contains(&value);
    all.iter()
        .copied()
        .filter(|entry| {
            if *entry == value {
                !on
            } else {
                values.contains(entry)
            }
        })
        .collect()
}

/// The matrix with one permission of one role turned on or off.
pub fn with_permission(matrix: &TeamMatrix, role: TeamRole, permission: Permission) -> TeamMatrix {
    let mut next = matrix.clone();
    for row in next.roles.iter_mut().filter(|row| row.role == role) {
        match permission {
            Permission::Item(permission) => {
                row.item = toggled(&ITEM_PERMISSIONS, &row.item, permission);
            }
            Permission::Team(permission) => {
                row.team = toggled(&TEAM_PERMISSIONS, &row.team, permission);
            }
        }
    }
    next
}

/// A cell of the matrix.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Permission {
    Item(ItemPermission),
    Team(TeamPermission),
}

impl Permission {
    /// `item.view`, `team.assign`: also the text's key under `teams.`.
    pub fn key(self) -> String {
        match self {
            Self::Item(permission) => format!("item.{}", item_name(permission)),
            Self::Team(permission) => format!("team.{}", permission.as_str()),
        }
    }

    /// Reads what [`Self::key`] writes.
    pub fn parse(key: &str) -> Option<Self> {
        let (group, name) = key.split_once('.')?;
        match group {
            "item" => ITEM_PERMISSIONS
                .into_iter()
                .find(|permission| item_name(*permission) == name)
                .map(Self::Item),
            "team" => TEAM_PERMISSIONS
                .into_iter()
                .find(|permission| permission.as_str() == name)
                .map(Self::Team),
            _ => None,
        }
    }
}

fn item_name(permission: ItemPermission) -> &'static str {
    match permission {
        ItemPermission::View => "view",
        ItemPermission::Edit => "edit",
        ItemPermission::Share => "share",
        ItemPermission::Link => "link",
        ItemPermission::Manage => "manage",
        ItemPermission::Delete => "delete",
        ItemPermission::Unknown => "unknown",
    }
}

/// `admin`, `manager`, …; also the text's key under `teams.roles.`.
pub fn role_name(role: TeamRole) -> &'static str {
    role.as_str()
}

pub fn parse_role(name: &str) -> Option<TeamRole> {
    ROLES.into_iter().find(|role| role.as_str() == name)
}

/// Why a change to the team was refused: the last admin cannot leave or step down (`TK3`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    LastAdmin,
    /// A malformed name or one's own; whether a name has an account is never said (`AK6`).
    Name,
    Failed,
}

/// What the screen says about `error`. `inviting` tells a 422 on an invitation from one on a role.
pub fn refused(error: &ApiError, inviting: bool) -> Refused {
    match (error.status, inviting) {
        (Some(422), true) => Refused::Name,
        (Some(422), false) => Refused::LastAdmin,
        _ => Refused::Failed,
    }
}

/// The team's own notebooks among those the user sees.
pub fn notebooks(all: &[NotebookSummary], team: Uuid) -> impl Iterator<Item = &NotebookSummary> {
    all.iter()
        .filter(move |notebook| notebook.item.owner == Owner::Team { team_id: team })
}

/// `all` or `assignees`; also the text's key under `teams.visibility.`.
pub fn visibility_name(mode: TeamVisibilityMode) -> &'static str {
    match mode {
        TeamVisibilityMode::All => "all",
        TeamVisibilityMode::Assignees => "assignees",
    }
}

pub fn parse_visibility(name: &str) -> Option<TeamVisibilityMode> {
    [TeamVisibilityMode::All, TeamVisibilityMode::Assignees]
        .into_iter()
        .find(|mode| visibility_name(*mode) == name)
}

/// Whether going from `from` to `to` lets more people see the object, so it is asked first (`V7`).
pub fn widens(from: TeamVisibilityMode, to: TeamVisibilityMode) -> bool {
    from == TeamVisibilityMode::Assignees && to == TeamVisibilityMode::All
}

/// Events on the team's page; the whole log has a tab of its own (`TK6`).
pub const LATEST: u32 = 20;

/// Events read at a time in the log (`A2`).
pub const LOG_PAGE: u32 = 50;

/// What the log narrows by, in the order they are shown (`A2`).
pub const ACTIVITY_KINDS: [ActivityKind; 8] = [
    ActivityKind::Created,
    ActivityKind::Completed,
    ActivityKind::Assigned,
    ActivityKind::Shared,
    ActivityKind::Linked,
    ActivityKind::Unlinked,
    ActivityKind::Recorded,
    ActivityKind::OwnerChanged,
];

/// The "last days" the log can be narrowed to.
pub const LAST_DAYS: [u32; 3] = [1, 7, 30];

/// The team's visible goals, routine adherence and overdue tasks on `today` (`TK6`, `V9`).
pub fn dashboard(team: Uuid, today: NaiveDate) -> Query<TeamDashboard> {
    Query::new(format!("/teams/{team}/dashboard"))
        .param("today", today.to_string())
        .about(topic())
        .about(Topic::Items)
}

/// What the log is narrowed to; empty and `None` mean everything.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Selection {
    pub people: Vec<Uuid>,
    pub kinds: Vec<ActivityKind>,
    pub last_days: Option<u32>,
}

/// The `GET /activity` filter for the team's log: always the team, then only what was chosen; the
/// server never sees an empty list. "Last days" counts back from `now` (`A2`).
pub fn filter(team: Uuid, selection: &Selection, now: DateTime<Utc>) -> ActivityFilter {
    ActivityFilter {
        team_ids: Some(vec![team]),
        people: (!selection.people.is_empty()).then(|| selection.people.clone()),
        kinds: (!selection.kinds.is_empty()).then(|| selection.kinds.clone()),
        since: selection
            .last_days
            .map(|days| now - Duration::days(i64::from(days))),
        until: None,
    }
}

/// A page of the team's activity: only events on what the user can see come back (`V9`).
pub fn activity(
    filter: &ActivityFilter,
    limit: u32,
    cursor: Option<&str>,
) -> Query<Page<Activity>> {
    let filter = serde_json::to_string(filter).unwrap_or_default();
    let query = Query::new("/activity")
        .param("filter", filter)
        .param("limit", limit.to_string());
    match cursor {
        Some(cursor) => query.param("cursor", cursor),
        None => query,
    }
    .about(topic())
    .about(Topic::Items)
}

/// `created`, …; also the text's key under `teams.activityLog.kinds.` and
/// `teams.dashboard.activity.`.
pub fn kind_name(kind: ActivityKind) -> Option<&'static str> {
    Some(match kind {
        ActivityKind::Created => "created",
        ActivityKind::Completed => "completed",
        ActivityKind::Assigned => "assigned",
        ActivityKind::Shared => "shared",
        ActivityKind::Linked => "linked",
        ActivityKind::Unlinked => "unlinked",
        ActivityKind::Recorded => "recorded",
        ActivityKind::OwnerChanged => "owner_changed",
        ActivityKind::Unknown => return None,
    })
}

/// "mert, Koşu nesnesini tamamladı": who is named from the team's members; someone who left is
/// "Biri", a change the system made "Sistem" (`V13`). A kind this client does not know says nothing.
pub fn activity_text(
    event: &Activity,
    names: &HashMap<Uuid, String>,
    language: Language,
) -> Option<String> {
    let key = Key::find(&format!(
        "teams.dashboard.activity.{}",
        kind_name(event.kind)?
    ))?;
    let who = match event.actor_id {
        None => language
            .text(crate::key!("teams.dashboard.system"))
            .to_owned(),
        Some(actor) => names.get(&actor).cloned().unwrap_or_else(|| {
            language
                .text(crate::key!("teams.dashboard.someone"))
                .to_owned()
        }),
    };
    Some(language.fill(key, &[("who", &who), ("title", &event.item_title)]))
}

/// A ratio as a whole percent; what cannot be read is 0.
pub fn percent(ratio: f64) -> i64 {
    if ratio.is_finite() {
        // A ratio is a small number; a percent of it fits.
        #[allow(clippy::cast_possible_truncation)]
        let percent = (ratio * 100.0).round() as i64;
        percent
    } else {
        0
    }
}

#[cfg(test)]
mod tests;
