//! Who may see and do what: previews and explanations of access (ARCHITECTURE §6).

use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

/// A team role, highest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum TeamRole {
    Admin,
    Manager,
    Member,
    Guest,
}

/// Why a user has access ("Why am I seeing this?", V11). Stored in `item_access.reasons`,
/// sorted in declaration order: direct relations first, inherited ones last.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[ts(export, rename = "AccessReason")]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Reason {
    /// Personal owner.
    Owner,
    Assignee,
    Watcher,
    /// Notebook member (on the notebook itself).
    Editor,
    Viewer,
    /// Role in the team that owns the item.
    TeamRole {
        team_id: Uuid,
        role: TeamRole,
    },
    /// Access to the notebook that contains this page.
    Notebook {
        notebook_id: Uuid,
    },
    /// The page is linked to an item the user can view (V3).
    Linked {
        item_id: Uuid,
    },
    /// Sent by a newer server; only ever read.
    #[serde(other)]
    #[ts(skip)]
    Unknown,
}

/// Role a previewed new member would get.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "AccessMemberRole")]
pub enum MemberRole {
    Assignee,
    Watcher,
    /// Notebook member who edits its pages.
    Editor,
    /// Notebook member who views its pages.
    Viewer,
}

/// The action to preview (V7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "action", rename_all = "snake_case")]
#[ts(export, rename = "AccessPreviewRequest")]
pub enum PreviewRequest {
    /// Link page `page_id` to item `item_id`.
    Link { page_id: Uuid, item_id: Uuid },
    /// Link task, routine or tracker `item_id` to goal `goal_id` (D8, D9). A link D8 refuses
    /// answers 422 with the reason as the `item_id` field's code.
    GoalLink { goal_id: Uuid, item_id: Uuid },
    /// Add `user_id` to item `item_id` with `role`.
    AddMember {
        item_id: Uuid,
        user_id: Uuid,
        role: MemberRole,
    },
    /// Set the team visibility mode of item `item_id` (V12, T5.2.5).
    SetVisibility {
        item_id: Uuid,
        visibility: PreviewVisibility,
    },
    /// Move page `page_id` to notebook `notebook_id` (Y8). Only the page's owner's move changes
    /// access; anyone else only moves their own placement (Y7), which opens nothing.
    MovePage { page_id: Uuid, notebook_id: Uuid },
}

/// A team item's visibility mode, as `PUT /items/{id}/visibility` takes it (V12).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "AccessPreviewVisibility")]
pub enum PreviewVisibility {
    All,
    Assignees,
}

/// Items whose viewers would grow, with the new viewers; empty if nobody gains access. When a
/// member is added, the item itself is not listed: only what else they would see (T7.7.4).
/// Empty means no warning is needed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct AccessPreview {
    pub items: Vec<PreviewObject>,
    /// Everyone in `items`, once, by name: what the confirmation dialog lists (V7).
    pub people: Vec<PreviewPerson>,
    /// Items whose viewers would shrink, with those who would lose access (Y8: moving a page
    /// out of a shared notebook). Left out when nobody loses anything.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<PreviewObject>>", optional)]
    pub losing: Vec<PreviewObject>,
    /// Everyone in `losing`, once, by name.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<PreviewPerson>>", optional)]
    pub losing_people: Vec<PreviewPerson>,
    /// Linking a page only: people who would see the page but still not the linked item (V3).
    /// The person linking is told so, and may add them to the item. Left out when there are none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<PreviewPerson>>", optional)]
    pub not_seeing: Vec<PreviewPerson>,
}

/// An item whose viewers would grow, named as the caller sees it (V7, V9).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, rename = "AccessPreviewObject")]
pub struct PreviewObject {
    pub item_id: Uuid,
    pub kind: String,
    pub title: String,
    /// Users who cannot view the item now and could afterwards, sorted.
    pub new_viewers: Vec<Uuid>,
}

/// Someone who would gain access.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, rename = "AccessPreviewPerson")]
pub struct PreviewPerson {
    pub id: Uuid,
    /// `None` if the account no longer exists, or for the person being added: the server does
    /// not reveal a name for an id the caller supplied.
    pub display_name: Option<String>,
}

/// One permission, as the API names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "AccessPermission")]
pub enum Permission {
    View,
    Edit,
    Share,
    Link,
    Manage,
    Delete,
    /// Sent by a newer server; only ever read.
    #[serde(other)]
    #[ts(skip)]
    Unknown,
}

/// "Why am I seeing this?" (V11): what the user may do on an item and every path that grants it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, rename = "AccessExplanation")]
pub struct Explanation {
    pub permissions: Vec<Permission>,
    /// Owner, member roles, team role, notebook or link (with the linked item).
    pub reasons: Vec<Reason>,
}

/// Users who would gain access to one item if an action went ahead (V7).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, rename = "AccessPreviewItem")]
pub struct PreviewItem {
    pub item_id: Uuid,
    /// Users who cannot view the item now and could afterwards, sorted.
    pub new_viewers: Vec<Uuid>,
}
