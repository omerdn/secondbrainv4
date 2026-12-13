//! Teams, their members, invitations and the role matrix.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

/// What a role may do on the team's items.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ItemPermission {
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

impl ItemPermission {
    /// Every value.
    pub const ALL: [Self; 6] = [
        Self::View,
        Self::Edit,
        Self::Share,
        Self::Link,
        Self::Manage,
        Self::Delete,
    ];
}

/// What a role may do in the team itself (TK3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum TeamPermission {
    CreateItems,
    Assign,
    InviteMembers,
    ManageTags,
    CreateNotebooks,
    ViewActivity,
    /// Sent by a newer server; only ever read.
    #[serde(other)]
    #[ts(skip)]
    Unknown,
}

impl TeamPermission {
    /// Every value.
    pub const ALL: [Self; 6] = [
        Self::CreateItems,
        Self::Assign,
        Self::InviteMembers,
        Self::ManageTags,
        Self::CreateNotebooks,
        Self::ViewActivity,
    ];

    /// The name on the wire and in the database.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::CreateItems => "create_items",
            Self::Assign => "assign",
            Self::InviteMembers => "invite_members",
            Self::ManageTags => "manage_tags",
            Self::CreateNotebooks => "create_notebooks",
            Self::ViewActivity => "view_activity",
            Self::Unknown => "unknown",
        }
    }

    /// The value with this name.
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.as_str() == value)
    }
}

/// One role's row of the matrix.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct RoleRights {
    pub role: TeamRole,
    pub item: Vec<ItemPermission>,
    pub team: Vec<TeamPermission>,
}

/// `GET`/`PUT /teams/{id}/matrix`: every role's rights, strongest role first. On `PUT` the admin
/// row is ignored (admins keep everything).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct TeamMatrix {
    pub roles: Vec<RoleRights>,
}

/// A role in a team (TK3), strongest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum TeamRole {
    Admin,
    Manager,
    Member,
    Guest,
}

impl TeamRole {
    /// The name on the wire and in the database.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Admin => "admin",
            Self::Manager => "manager",
            Self::Member => "member",
            Self::Guest => "guest",
        }
    }

    /// The value with this name.
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        [Self::Admin, Self::Manager, Self::Member, Self::Guest]
            .into_iter()
            .find(|role| role.as_str() == value)
    }
}

/// A team (TK1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Team {
    pub id: Uuid,
    pub name: String,
    /// `#rrggbb`.
    pub color: String,
    pub logo_url: Option<String>,
    #[ts(type = "string")]
    pub created_at: DateTime<Utc>,
    /// The caller's role.
    pub role: TeamRole,
}

/// One member, or someone invited.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TeamMember {
    pub user_id: Uuid,
    pub display_name: String,
    pub role: TeamRole,
    /// `false` while the invitation waits (TK2).
    pub active: bool,
}

/// `GET /teams/{id}`: a team its members see.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TeamDetail {
    pub team: Team,
    pub members: Vec<TeamMember>,
}

/// An invitation waiting for the caller (TK2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TeamInvitation {
    pub team_id: Uuid,
    pub team_name: String,
    pub role: TeamRole,
    pub invited_by: Option<Uuid>,
    #[ts(type = "string")]
    pub invited_at: DateTime<Utc>,
}

/// `POST /teams` body.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct CreateTeamRequest {
    pub name: String,
    /// `#rrggbb`, lower case.
    pub color: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub logo_url: Option<String>,
}

/// `POST /teams/{id}/invitations` body.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct InviteToTeamRequest {
    pub user_id: Uuid,
    pub role: TeamRole,
}

/// `POST /teams/{id}/invitations/by-username` body (T7.7.48): someone who is not a friend, by
/// username, as people are only found by username (AK6). The answer is the same whether the
/// name belongs to an account (TK2, V9).
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct InviteToTeamByUsernameRequest {
    pub username: String,
    pub role: TeamRole,
}

/// `PUT /teams/{id}/members/{user_id}/role` body.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct SetRoleRequest {
    pub role: TeamRole,
}
