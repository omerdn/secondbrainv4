//! Friends (PRD `AK1`–`AK6`, T8.7.1): requests, blocks, nudges and reactions to friends'
//! completions. The server keeps every rule; this says ahead what it would answer when the client
//! already knows, and turns its answers into what the screen tells.
//!
//! - A request is sent by username only (`AK6`). The server answers the same whether the name has
//!   an account, so nothing here says whether someone exists.
//! - After a declined request the same name cannot be asked again for [`DECLINE_COOLDOWN_DAYS`],
//!   and no more than [`REQUESTS_PER_DAY`] requests go out in a day (`AK2`).
//! - A friend can be nudged once a day (`AK3`).
//! - Requests come with a notification, so the lists follow [`Topic::Notifications`] too.

use std::collections::HashSet;

use uuid::Uuid;

use crate::api::{ApiError, Failure};
use crate::contracts::error::ErrorCode;
use crate::contracts::items::{Activity, ActivityKind, ReactionCount};
use crate::contracts::page::Page;
use crate::contracts::social::{BlockedUser, Friend, IncomingRequest, OutgoingRequest};
use crate::state::{Query, Topic};

/// The days a declined request keeps the same name from being asked again (`AK2`).
pub const DECLINE_COOLDOWN_DAYS: u32 = 30;
/// The requests one person may send in a day (`AK2`).
pub const REQUESTS_PER_DAY: u32 = 20;
/// The emoji the server takes as reactions (`AK4`), in its order.
pub const REACTIONS: [&str; 6] = ["👏", "🔥", "💪", "🎉", "❤️", "👍"];
/// Activity read for the friends' list: the latest is enough.
pub const FEED_LIMIT: usize = 50;
/// Friends' completions shown.
pub const SHOWN: usize = 10;

/// What friends, requests and blocks concern.
pub fn topic() -> Topic {
    Topic::kind("friends")
}

pub fn friends() -> Query<Vec<Friend>> {
    Query::new("/friends")
        .about(topic())
        .about(Topic::Notifications)
}

pub fn incoming() -> Query<Vec<IncomingRequest>> {
    Query::new("/friend-requests/incoming")
        .about(topic())
        .about(Topic::Notifications)
}

pub fn outgoing() -> Query<Vec<OutgoingRequest>> {
    Query::new("/friend-requests/outgoing")
        .about(topic())
        .about(Topic::Notifications)
}

pub fn blocked() -> Query<Vec<BlockedUser>> {
    Query::new("/blocks").about(topic())
}

/// The latest activity on what the user sees; friends' completions are picked from it.
pub fn feed() -> Query<Page<Activity>> {
    Query::new("/activity")
        .param("limit", FEED_LIMIT.to_string())
        .about(topic())
        .about(Topic::Items)
}

/// A username as the server compares it: case and the Turkish letters do not count (`AK6`).
pub fn key(name: &str) -> String {
    name.trim()
        .chars()
        .map(|c| match c {
            'ç' | 'Ç' => 'c',
            'ğ' | 'Ğ' => 'g',
            'ı' | 'İ' => 'i',
            'ö' | 'Ö' => 'o',
            'ş' | 'Ş' => 's',
            'ü' | 'Ü' => 'u',
            other => other.to_ascii_lowercase(),
        })
        .collect()
}

/// What a request to a name would meet, as far as the lists already tell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ahead {
    /// Nothing known stands in the way; the server decides.
    Open,
    /// It is one's own name.
    Oneself,
    /// They are friends already.
    Friends,
    /// A request to them is waiting for an answer.
    Waiting,
    /// The user blocked them: unblock first (`AK2`).
    Blocked,
}

/// What sending to `name` would meet, from the user's own name and lists.
pub fn ahead(
    name: &str,
    own: &str,
    friends: &[Friend],
    outgoing: &[OutgoingRequest],
    blocked: &[BlockedUser],
) -> Ahead {
    let wanted = key(name);
    let same = |other: &str| key(other) == wanted;
    if wanted.is_empty() {
        Ahead::Open
    } else if same(own) {
        Ahead::Oneself
    } else if friends.iter().any(|friend| same(&friend.display_name)) {
        Ahead::Friends
    } else if outgoing.iter().any(|request| same(&request.to)) {
        Ahead::Waiting
    } else if blocked.iter().any(|user| same(&user.display_name)) {
        Ahead::Blocked
    } else {
        Ahead::Open
    }
}

/// Why a request did not go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    /// Too many today (`AK2`).
    TooMany,
    /// The name was asked recently, or a request to it was declined: [`DECLINE_COOLDOWN_DAYS`].
    Cooling,
    /// Not a username, one's own, or someone the user blocked.
    Name,
    /// Anything else; trying again may help.
    Failed,
}

/// What the server's refusal of a request means.
pub fn refused(error: &ApiError) -> Refused {
    match error.failure {
        Failure::Server(ErrorCode::RateLimited) => Refused::TooMany,
        Failure::Server(ErrorCode::Conflict) => Refused::Cooling,
        Failure::Server(ErrorCode::ValidationFailed) => Refused::Name,
        _ => Refused::Failed,
    }
}

/// How a nudge went (`AK3`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Nudge {
    Sent,
    /// Already nudged today: tomorrow again.
    Today,
    /// No longer friends, or something else.
    Failed,
}

pub fn nudged(answer: Result<(), &ApiError>) -> Nudge {
    match answer {
        Ok(()) => Nudge::Sent,
        Err(error) if error.failure == Failure::Server(ErrorCode::RateLimited) => Nudge::Today,
        Err(_) => Nudge::Failed,
    }
}

/// Friends' completions and tracker entries, newest first, that the user can react to (`AK4`).
pub fn completions<'a>(
    feed: &'a [Activity],
    friends: &HashSet<Uuid>,
    me: Uuid,
) -> impl Iterator<Item = &'a Activity> {
    feed.iter()
        .filter(move |event| {
            matches!(event.kind, ActivityKind::Completed | ActivityKind::Recorded)
                && event
                    .actor_id
                    .is_some_and(|actor| actor != me && friends.contains(&actor))
        })
        .take(SHOWN)
}

/// Whether pressing `emoji` takes the user's reaction back: it does when it is already theirs.
pub fn takes_back(reactions: &[ReactionCount], emoji: &str) -> bool {
    reactions
        .iter()
        .any(|reaction| reaction.emoji == emoji && reaction.mine)
}

/// How many reacted with `emoji`.
pub fn count(reactions: &[ReactionCount], emoji: &str) -> i64 {
    reactions
        .iter()
        .find(|reaction| reaction.emoji == emoji)
        .map_or(0, |reaction| reaction.count)
}

#[cfg(test)]
mod tests;
