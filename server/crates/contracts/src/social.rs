//! Friends, friend requests and blocks.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

/// `POST /friend-requests` body.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "SendFriendRequestRequest")]
pub struct SendFriendRequest {
    pub username: String,
}

/// A request the caller sent; whether the name has an account is not said (AK2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, rename = "OutgoingFriendRequest")]
pub struct OutgoingRequest {
    pub id: Uuid,
    /// The username as the sender typed it; an e-mail address for requests sent before AK6.
    pub to: String,
    #[ts(type = "string")]
    pub created_at: DateTime<Utc>,
}

/// A request the caller received.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, rename = "IncomingFriendRequest")]
pub struct IncomingRequest {
    pub id: Uuid,
    pub from_user: Uuid,
    pub from_name: String,
    #[ts(type = "string")]
    pub created_at: DateTime<Utc>,
}

/// One of the caller's friends.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Friend {
    pub user_id: Uuid,
    pub display_name: String,
    #[ts(type = "string")]
    pub since: DateTime<Utc>,
}

/// Someone the caller blocked.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct BlockedUser {
    pub user_id: Uuid,
    pub display_name: String,
    #[ts(type = "string")]
    pub since: DateTime<Utc>,
}
