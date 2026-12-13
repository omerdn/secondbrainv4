//! Items and what every kind shares: members, invitations, links, tags, filters, activity, modules.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

/// What happened.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ActivityKind {
    Created,
    Completed,
    /// Someone became an assignee.
    Assigned,
    /// Someone became a watcher or a notebook member.
    Shared,
    Linked,
    Unlinked,
    /// Someone entered a value on a tracker (AK4, T3.5.4).
    Recorded,
    /// The owner handed the item to one of its members (N5, T7.7.22).
    OwnerChanged,
    /// Sent by a newer server; only ever read.
    #[serde(other)]
    #[ts(skip)]
    Unknown,
}

impl ActivityKind {
    /// The name on the wire and in the database.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Created => "created",
            Self::Completed => "completed",
            Self::Assigned => "assigned",
            Self::Shared => "shared",
            Self::Linked => "linked",
            Self::Unlinked => "unlinked",
            Self::Recorded => "recorded",
            Self::OwnerChanged => "owner_changed",
            Self::Unknown => "unknown",
        }
    }

    /// The value with this name.
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "created" => Some(Self::Created),
            "completed" => Some(Self::Completed),
            "assigned" => Some(Self::Assigned),
            "shared" => Some(Self::Shared),
            "linked" => Some(Self::Linked),
            "unlinked" => Some(Self::Unlinked),
            "recorded" => Some(Self::Recorded),
            "owner_changed" => Some(Self::OwnerChanged),
            _ => None,
        }
    }
}

/// Narrows the activity feed (A2, T5.2.7): the `filter` of `GET /activity`, as JSON. Rows
/// narrow each other; values in a row are alternatives. It only ever narrows what the reader
/// can see.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct ActivityFilter {
    /// Events on items owned by these teams (TK6).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub team_ids: Option<Vec<Uuid>>,
    /// Events made by these people.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub people: Option<Vec<Uuid>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub kinds: Option<Vec<ActivityKind>>,
    /// From this moment on (included).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub since: Option<DateTime<Utc>>,
    /// Before this moment.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub until: Option<DateTime<Utc>>,
}

/// An activity event as the API returns it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Activity {
    pub id: Uuid,
    /// `None` when the system made the change (V13).
    pub actor_id: Option<Uuid>,
    pub item_id: Uuid,
    /// The item's kind and title, which the reader can see (A2), for a feed (AK4).
    pub item_kind: String,
    pub item_title: String,
    pub kind: ActivityKind,
    /// The other end of a link; always an item the reader can view.
    pub related_item_id: Option<Uuid>,
    /// Who joined, for [`ActivityKind::Assigned`] and [`ActivityKind::Shared`]; the new owner
    /// for [`ActivityKind::OwnerChanged`].
    pub member_user_id: Option<Uuid>,
    pub member_role: Option<InvitationRole>,
    pub created_at: DateTime<Utc>,
    /// Emoji reactions to a completion (AK4): counts and the reader's own, never names.
    pub reactions: Vec<ReactionCount>,
}

/// One shared item the caller owns, and who gets it if they delete their account.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct OwnedSharedItem {
    pub item_id: Uuid,
    pub kind: String,
    pub title: String,
    pub heir_id: Uuid,
    pub heir_name: String,
}

/// `PUT /items/{id}/owner` body: the member who becomes the owner.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct TransferOwnershipRequest {
    pub user_id: Uuid,
}

/// Which timestamp a date filter looks at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "ItemFilterDateField")]
pub enum DateField {
    Created,
    Updated,
    LastTouched,
}

/// A time range: `from` is included, `to` is not. `last_days` is a range relative to when the
/// filter runs, so a saved view such as "the last 7 days" keeps moving (T1.5.7); it cannot be
/// combined with `from` or `to`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "ItemFilterDate")]
pub struct DateFilter {
    pub field: DateField,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub from: Option<DateTime<Utc>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub to: Option<DateTime<Utc>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub last_days: Option<u16>,
}

/// What to show. An absent or empty dimension does not filter.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct ItemFilter {
    /// The caller's own tags.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub tag_ids: Option<Vec<Uuid>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub kinds: Option<Vec<String>>,
    /// Items shared with any of these friends (F1, F3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub people: Option<Vec<Uuid>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub team_ids: Option<Vec<Uuid>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub date: Option<DateFilter>,
    /// Kind-specific status values.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub statuses: Option<Vec<String>>,
    /// Active when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub state: Option<ListState>,
    /// Only items nobody but the caller can see: what a goal of theirs alone may take (D8).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub unshared: Option<bool>,
}

/// The membership an invitation offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum InvitationRole {
    Assignee,
    Watcher,
    /// Notebook member who edits its pages.
    Editor,
    /// Notebook member who views its pages.
    Viewer,
}

impl InvitationRole {
    /// The role's stable name, as the API writes it.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Assignee => "assignee",
            Self::Watcher => "watcher",
            Self::Editor => "editor",
            Self::Viewer => "viewer",
        }
    }

    /// The value with this name.
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "assignee" => Some(Self::Assignee),
            "watcher" => Some(Self::Watcher),
            "editor" => Some(Self::Editor),
            "viewer" => Some(Self::Viewer),
            _ => None,
        }
    }
}

/// Where an invitation stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum InvitationStatus {
    Pending,
    Accepted,
    Declined,
    /// No longer valid when answered: the inviter lost the right to share, V1 stopped holding,
    /// or the item went to the trash.
    Expired,
}

impl InvitationStatus {
    /// The value with this name.
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "pending" => Some(Self::Pending),
            "accepted" => Some(Self::Accepted),
            "declined" => Some(Self::Declined),
            "expired" => Some(Self::Expired),
            _ => None,
        }
    }
}

/// An invitation as the API returns it. The title is what the invitee decides on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Invitation {
    pub id: Uuid,
    pub item_id: Uuid,
    pub item_kind: String,
    pub item_title: String,
    pub from_user: Uuid,
    pub to_user: Uuid,
    pub role: InvitationRole,
    pub status: InvitationStatus,
    pub created_at: DateTime<Utc>,
    pub responded_at: Option<DateTime<Utc>>,
}

/// `POST /items/{id}/invitations` body.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CreateInvitationRequest {
    pub to_user: Uuid,
    pub role: InvitationRole,
}

/// Which end of the link the listed item is, seen from the item being read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum LinkDirection {
    /// The item being read links to `item`.
    Outgoing,
    /// `item` links to the item being read.
    Incoming,
}

/// A link as the API returns it. Links whose other end the caller cannot see are never
/// returned (V9).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ItemLink {
    pub id: Uuid,
    pub direction: LinkDirection,
    /// The other end of the link.
    pub item: Item,
    pub created_at: DateTime<Utc>,
}

/// What a member is to the item (N2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum MemberRole {
    Owner,
    Assignee,
    Editor,
    Watcher,
    Viewer,
    /// Sent by a newer server; only ever read.
    #[serde(other)]
    #[ts(skip)]
    Unknown,
}

/// One person and their roles on the item, strongest first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ItemMember {
    pub user_id: Uuid,
    pub display_name: String,
    pub roles: Vec<MemberRole>,
    /// On the item only through a goal it is linked to (D9): nobody can remove them, and they
    /// cannot leave, while they stay on the goal.
    pub via_goal: bool,
}

/// An invitation not answered yet; only the owner sees these.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct PendingMember {
    pub invitation_id: Uuid,
    pub user_id: Uuid,
    pub display_name: String,
    pub role: InvitationRole,
}

/// `GET /items/{id}/members`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ItemMembers {
    pub members: Vec<ItemMember>,
    pub pending: Vec<PendingMember>,
    /// Whether the caller may invite and remove others (V5).
    pub can_manage: bool,
    /// Items whose members follow this one (R14): whoever is added or removed here is added to
    /// or removed from these too. Only those the caller can view.
    pub synced_with: Vec<SyncedItem>,
}

/// Who owns an item (N1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(export, rename = "ItemOwner")]
pub enum Owner {
    User { user_id: Uuid },
    Team { team_id: Uuid },
}

/// An item as the API returns it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Item {
    pub id: Uuid,
    /// `task`, `routine`, `goal`, `tracker`, `notebook`, `page` or `module:<name>`.
    pub kind: String,
    pub title: String,
    pub description: Option<String>,
    pub owner: Owner,
    /// Who of the team sees a team item (V12); `null` for personal items.
    pub team_visibility: Option<TeamVisibilityMode>,
    pub created_by: Uuid,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub last_touched_at: DateTime<Utc>,
    /// Set while archived (reversible, N4).
    pub archived_at: Option<DateTime<Utc>>,
    /// Set while in the trash; purged 30 days later (N4).
    pub deleted_at: Option<DateTime<Utc>>,
}

/// Which items a list returns.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "ItemListState")]
pub enum ListState {
    /// Neither archived nor in the trash.
    #[default]
    Active,
    Archived,
    /// In the trash; only items the caller may delete (restore).
    Trash,
}

/// `GET /items` query.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, TS)]
#[ts(export, rename = "ListItemsQuery")]
pub struct ListQuery {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub state: Option<ListState>,
}

/// `POST /items` body: a personal item. Team items are created with
/// [`crate::CreateTeamItemRequest`] (T5.1.3).
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CreateItemRequest {
    pub kind: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub description: Option<String>,
}

/// `PATCH /items/{id}` body: only the fields present change. An empty `description` clears it.
#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct UpdateItemRequest {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub description: Option<String>,
}

/// A module and whether it is on (`GET /modules`, `GET /teams/{id}/modules`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ModuleState {
    pub key: String,
    /// Turned on for this owner: the person themselves, or the team.
    pub enabled: bool,
    /// The person may use it: on for them or for one of their teams ([`gate`]). For a team, the
    /// same as `enabled`.
    pub available: bool,
}

/// `PUT /modules/{key}` and `PUT /teams/{id}/modules/{key}` body.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct SetModuleRequest {
    pub enabled: bool,
}

/// `PUT /activity/{id}/reaction` body.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "ReactRequest")]
pub struct ReactRequest {
    pub emoji: String,
}

/// How many people reacted with one emoji, and whether the reader is one of them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, rename = "ActivityReaction")]
pub struct ReactionCount {
    pub emoji: String,
    pub count: i64,
    pub mine: bool,
}

/// An item whose members follow this one (R14), as `GET /items/{id}/members` lists it, so the
/// person adding or removing someone is told first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SyncedItem {
    pub id: Uuid,
    pub kind: String,
    pub title: String,
}

/// `PUT /tags/order` body: the person's own order of tag ids.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SetTagOrderRequest {
    /// The whole own order, first to last. Ids the caller cannot see are ignored; visible tags
    /// left out go back to "not placed" (last).
    pub tag_ids: Vec<Uuid>,
}

/// A tag as the API returns it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Tag {
    pub id: Uuid,
    /// The owning team for a team tag, shown in the team's color (E3); `null` for a personal tag.
    pub team_id: Option<Uuid>,
    pub name: String,
    /// `#rrggbb`, lowercase.
    pub color: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// `GET /tags/item-ids`: the active items the caller can see that carry at least one of the chosen
/// tags, for the app-wide tag filter (E6, ADR-0027).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TaggedItemIds {
    pub item_ids: Vec<Uuid>,
    /// More items matched than [`TAGGED_IDS_LIMIT`]; only that many are listed.
    pub truncated: bool,
}

/// `POST /tags` body.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CreateTagRequest {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub color: Option<String>,
}

/// `PATCH /tags/{id}` body: only the fields present change. An empty `color` clears it.
#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct UpdateTagRequest {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub color: Option<String>,
}

/// `PUT /items/{id}/members/{user_id}` body: a team item's member, added directly (TK2).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct AddTeamMemberRequest {
    pub role: InvitationRole,
}

/// Who of the team sees a team item (V12).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum TeamVisibilityMode {
    /// Every team member, according to their role.
    #[default]
    All,
    /// Only the creator, the assignees, the watchers and managers and above.
    Assignees,
}

impl TeamVisibilityMode {
    /// The stored name (`items.team_visibility`).
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Assignees => "assignees",
        }
    }

    /// The value with this name.
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "all" => Some(Self::All),
            "assignees" => Some(Self::Assignees),
            _ => None,
        }
    }
}

/// `POST /teams/{team_id}/items` body.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CreateTeamItemRequest {
    pub kind: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub description: Option<String>,
    /// `all` when absent (V12).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub visibility: Option<TeamVisibilityMode>,
    /// Team members responsible for the item (TK4); the creator is not added (N3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub assignees: Option<Vec<Uuid>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub watchers: Option<Vec<Uuid>>,
}

/// Where a new task, routine, goal or tracker goes when its team is chosen (T5.1.8): the
/// `team` field of their create requests. Absent, the item is personal.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TeamPlacementRequest {
    pub team_id: Uuid,
    /// `all` when absent (V12).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub visibility: Option<TeamVisibilityMode>,
    /// Team members responsible for the item (TK4); the creator is not added (N3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub assignees: Option<Vec<Uuid>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub watchers: Option<Vec<Uuid>>,
}

/// `PUT /items/{id}/visibility` body.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SetTeamVisibilityRequest {
    pub visibility: TeamVisibilityMode,
}

/// A saved view as the API returns it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SavedView {
    pub id: Uuid,
    pub name: String,
    pub filter: ItemFilter,
    /// Shown in the sidebar (F2).
    pub pinned: bool,
    /// Order among the views; lower comes first.
    pub position: i32,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// `POST /saved-views` body.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CreateSavedViewRequest {
    pub name: String,
    pub filter: ItemFilter,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub pinned: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub position: Option<i32>,
}

/// `PATCH /saved-views/{id}` body: only the fields present change.
#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct UpdateSavedViewRequest {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub filter: Option<ItemFilter>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub pinned: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub position: Option<i32>,
}

/// `GET /items/filter` and `GET /activity` query. The filter is JSON because it holds lists.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FilterQuery {
    /// An [`ItemFilter`] or an [`ActivityFilter`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filter: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<String>,
}

/// `GET /tags/item-ids` query: comma-separated tag ids.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TaggedQuery {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tag_ids: Option<String>,
}
