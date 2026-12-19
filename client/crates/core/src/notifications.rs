//! The notification center (PRD `BL1`–`BL4`, T8.7.2): what each notification says, what it opens,
//! how an invitation in it is answered, and the channels of each type.
//!
//! - Unread ones are the main list; read ones are under their own tab (`BL4`).
//! - An answered invitation states its answer instead of offering the buttons again (`BL4`).
//! - A notification opens what it is about. What the user may no longer see is not read here: the
//!   screen it opens asks the server, which answers 404, and nothing of it shows.
//! - Every type has its channels: in the app, push and e-mail (`BL3`).

use chrono::NaiveDate;
use uuid::Uuid;

use crate::contracts::notifications::{
    Channel, InvitationAnswer, NotificationKind, NotificationList, NotificationPayload,
    NotificationPreference, SharingChangeKind, WeeklySummary,
};
use crate::i18n::{DayStyle, Key, Language, Width};
use crate::key;
use crate::route::{Route, Screen};
use crate::search::screen_of;
use crate::state::{Query, Topic};

/// The channels in the order they are shown (`BL3`).
pub const CHANNELS: [Channel; 3] = [Channel::InApp, Channel::Push, Channel::Email];

/// The unread notifications, or the read ones (`BL4`). The unread list is the one the badge on the
/// navigation follows, so a change to it shows there at once.
pub fn list(read: bool) -> Query<NotificationList> {
    Query::new("/notifications")
        .param("read", if read { "true" } else { "false" })
        .about(Topic::Notifications)
}

/// What the channel preferences concern; a new notification does not change them.
pub fn preferences_topic() -> Topic {
    Topic::kind("notification-preferences")
}

pub fn preferences() -> Query<Vec<NotificationPreference>> {
    Query::new("/notifications/preferences").about(preferences_topic())
}

/// A type's channels after turning `channel` on or off, in the order of [`CHANNELS`]. With none
/// left the type is off (`BL3`).
pub fn toggled(channels: &[Channel], channel: Channel) -> Vec<Channel> {
    if channels.contains(&channel) {
        channels.iter().copied().filter(|c| *c != channel).collect()
    } else {
        CHANNELS
            .into_iter()
            .filter(|c| *c == channel || channels.contains(c))
            .collect()
    }
}

/// `notifications.kinds.<kind>`; `None` for a type this client does not know.
pub fn kind_name(kind: NotificationKind) -> Option<Key> {
    Key::find(&format!("notifications.kinds.{}", kind.as_str()))
}

/// `notifications.channels.<channel>`.
pub fn channel_name(channel: Channel) -> Option<Key> {
    Key::find(&format!("notifications.channels.{}", channel.as_str()))
}

/// What a notification opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// A screen, maybe with an object over it.
    Route(Route),
    /// An object whose kind is not in the notification: it is read first to find its screen.
    Item(Uuid),
}

/// What `payload` opens (`BL1`); `None` when it opens nothing, or nothing this client has a screen
/// for yet.
pub fn target(payload: &NotificationPayload) -> Option<Target> {
    use NotificationPayload as P;
    let item = |kind: &str, id: Uuid| {
        screen_of(kind).map(|screen| {
            Target::Route(Route {
                screen,
                detail: Some(id),
            })
        })
    };
    match payload {
        P::RoutineReminder { routine_id, .. } => item("routine", *routine_id),
        P::Reaction {
            item_id, item_kind, ..
        }
        | P::Assignment {
            item_id, item_kind, ..
        }
        | P::InvitationDeclined {
            item_id, item_kind, ..
        }
        | P::GoalAccessDeclined {
            item_id, item_kind, ..
        } => item(item_kind, *item_id),
        P::ForgottenReminder { .. } => Some(Target::Route(Route::screen(Screen::Today))),
        P::TeamInvitationDeclined { team_id, .. } => Some(Target::Route(Route {
            screen: Screen::Teams,
            detail: Some(*team_id),
        })),
        P::SessionInvitation { .. } => Some(Target::Route(Route::screen(Screen::Session))),
        P::SharingChange {
            change: SharingChangeKind::BecameOwner,
            item_id: Some(id),
            ..
        } => Some(Target::Item(*id)),
        _ => None,
    }
}

/// What an invitation in a notification is about, so it can be answered there (`BL4`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Invitation {
    /// Sharing an object; accepted, the object opens.
    Item { id: Uuid, item: Uuid },
    /// Joining a team (`TK2`).
    Team { team: Uuid },
    /// Letting someone on a goal see one of the user's objects (`D10`).
    Access { request: Uuid },
}

impl Invitation {
    /// The invitation in `payload`, and its answer if it was answered.
    pub fn of(payload: &NotificationPayload) -> Option<(Self, Option<InvitationAnswer>)> {
        use NotificationPayload as P;
        match payload {
            P::Invitation {
                invitation_id,
                item_id,
                answer,
                ..
            } => Some((
                Self::Item {
                    id: *invitation_id,
                    item: *item_id,
                },
                *answer,
            )),
            P::TeamInvitation {
                team_id, answer, ..
            } => Some((Self::Team { team: *team_id }, *answer)),
            P::GoalAccessRequest {
                request_id, answer, ..
            } => Some((
                Self::Access {
                    request: *request_id,
                },
                *answer,
            )),
            _ => None,
        }
    }

    /// Where the answer goes.
    pub fn path(self, accept: bool) -> String {
        let (base, yes) = match self {
            Self::Item { id, .. } => (format!("/invitations/{id}"), "accept"),
            Self::Team { team } => (format!("/teams/{team}"), "join"),
            Self::Access { request } => (format!("/goal-access-requests/{request}"), "accept"),
        };
        format!("{base}/{}", if accept { yes } else { "decline" })
    }

    /// The text of the button that says yes: letting someone see is "İzin ver".
    pub fn accept_key(self) -> Key {
        match self {
            Self::Access { .. } => key!("notifications.allow"),
            Self::Item { .. } | Self::Team { .. } => key!("notifications.accept"),
        }
    }

    /// What is said in place of the buttons once it is answered (`BL4`).
    pub fn answered_key(self, answer: InvitationAnswer) -> Key {
        match (self, answer) {
            (_, InvitationAnswer::Expired) => key!("notifications.answered.expired"),
            (_, InvitationAnswer::Declined) => key!("notifications.answered.declined"),
            (Self::Team { .. }, InvitationAnswer::Accepted) => key!("notifications.teamJoined"),
            (Self::Access { .. }, InvitationAnswer::Accepted) => {
                key!("notifications.goalAccessAccepted")
            }
            (Self::Item { .. }, InvitationAnswer::Accepted) => {
                key!("notifications.answered.accepted")
            }
        }
    }
}

/// The one line of a notification.
pub fn text(payload: &NotificationPayload, language: Language) -> String {
    use NotificationPayload as P;
    let fill = |key: Key, values: &[(&str, &str)]| language.fill(key, values);
    match payload {
        P::Invitation {
            item_kind,
            item_title,
            from_name,
            ..
        } => {
            let kind = kind_of(item_kind, language);
            fill(
                key!("notifications.invitation"),
                &[("from", from_name), ("title", item_title), ("kind", &kind)],
            )
        }
        P::InvitationDeclined {
            item_title,
            from_name,
            ..
        } => fill(
            key!("notifications.invitationDeclined"),
            &[("from", from_name), ("title", item_title)],
        ),
        P::GoalAccessRequest {
            goal_title,
            item_title,
            user_name,
            ..
        } => match goal_title {
            Some(goal) => fill(
                key!("notifications.goalAccessRequestIn"),
                &[("user", user_name), ("title", item_title), ("goal", goal)],
            ),
            None => fill(
                key!("notifications.goalAccessRequest"),
                &[("user", user_name), ("title", item_title)],
            ),
        },
        P::GoalAccessDeclined {
            item_title,
            user_name,
            owner_name,
            ..
        } => fill(
            key!("notifications.goalAccessDeclined"),
            &[
                ("owner", owner_name),
                ("user", user_name),
                ("title", item_title),
            ],
        ),
        P::RoutineReminder { title, time, .. } => fill(
            key!("notifications.routineReminder"),
            &[("title", title), ("time", time)],
        ),
        P::SubscriptionReminder {
            title,
            amount,
            renewal_date,
            ..
        } => {
            let amount = format!("{} TL", language.amount(amount));
            let date = short_day(*renewal_date, language);
            fill(
                key!("notifications.subscriptionReminder"),
                &[("title", title), ("amount", &amount), ("date", &date)],
            )
        }
        P::Nudge { from_name, .. } => fill(key!("notifications.nudge"), &[("from", from_name)]),
        P::Reaction {
            item_title,
            from_name,
            emoji,
            activity_kind,
            ..
        } => {
            let key = if activity_kind.as_deref() == Some("recorded") {
                key!("notifications.reactionEntry")
            } else {
                key!("notifications.reaction")
            };
            fill(
                key,
                &[("from", from_name), ("emoji", emoji), ("title", item_title)],
            )
        }
        P::Assignment {
            item_title,
            subtask_title,
            from_name,
            ..
        } => match subtask_title {
            Some(subtask) => fill(
                key!("notifications.assignmentSubtask"),
                &[
                    ("from", from_name),
                    ("title", item_title),
                    ("subtask", subtask),
                ],
            ),
            None => fill(
                key!("notifications.assignment"),
                &[("from", from_name), ("title", item_title)],
            ),
        },
        P::SharingChange {
            change,
            item_title,
            from_name,
            ..
        } => match change {
            SharingChangeKind::BecameOwner => {
                fill(key!("notifications.sharingOwner"), &[("title", item_title)])
            }
            SharingChangeKind::Removed | SharingChangeKind::Unknown => fill(
                key!("notifications.sharingRemoved"),
                &[("from", from_name), ("title", item_title)],
            ),
        },
        P::ForgottenReminder { count, titles, .. } => language.count(
            key!("notifications.forgotten"),
            i64::from(*count),
            &[("titles", &titles.join(", "))],
        ),
        P::TeamInvitation {
            team_name,
            role,
            from_name,
            ..
        } => {
            let role = Key::find(&format!("notifications.teamRoles.{}", role.as_str()))
                .map(|key| language.text(key))
                .unwrap_or_default();
            fill(
                key!("notifications.teamInvitation"),
                &[("from", from_name), ("team", team_name), ("role", role)],
            )
        }
        P::TeamInvitationDeclined {
            team_name,
            from_name,
            ..
        } => fill(
            key!("notifications.teamInvitationDeclined"),
            &[("from", from_name), ("team", team_name)],
        ),
        P::SessionInvitation { from_name, .. } => fill(
            key!("notifications.sessionInvitation"),
            &[("from", from_name)],
        ),
        P::WeeklySummary(summary) => {
            let from = short_day(summary.week_start, language);
            let to = short_day(summary.week_end, language);
            fill(
                key!("notifications.weeklySummary"),
                &[("from", &from), ("to", &to)],
            )
        }
        P::Unknown => language.text(key!("notifications.unknown")).to_owned(),
    }
}

/// A part of the weekly summary: its heading and its lines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SummaryPart {
    pub title: String,
    pub lines: Vec<String>,
}

/// The weekly summary's parts; empty ones are left out (`OZ1`).
pub fn summary_parts(summary: &WeeklySummary, language: Language) -> Vec<SummaryPart> {
    let mut parts = Vec::new();
    if !summary.routines.is_empty() {
        parts.push(SummaryPart {
            title: language
                .text(key!("notifications.summary.routines"))
                .to_owned(),
            lines: summary
                .routines
                .iter()
                .map(|routine| {
                    let line = language.fill(
                        key!("notifications.summary.routine"),
                        &[
                            ("title", &routine.title),
                            ("done", &routine.done_days.to_string()),
                            ("due", &routine.scheduled_days.to_string()),
                        ],
                    );
                    if routine.streak > 0 {
                        let streak = language.fill(
                            key!("notifications.summary.streak"),
                            &[("count", &routine.streak.to_string())],
                        );
                        format!("{line} · {streak}")
                    } else {
                        line
                    }
                })
                .collect(),
        });
    }
    if !summary.goals.is_empty() {
        parts.push(SummaryPart {
            title: language
                .text(key!("notifications.summary.goals"))
                .to_owned(),
            lines: summary
                .goals
                .iter()
                .map(|goal| {
                    language.fill(
                        key!("notifications.summary.goal"),
                        &[
                            ("title", &goal.title),
                            ("actual", &goal.actual_percent.to_string()),
                            ("expected", &goal.expected_percent.to_string()),
                        ],
                    )
                })
                .collect(),
        });
    }
    if !summary.sessions.is_empty() {
        parts.push(SummaryPart {
            title: language.fill(
                key!("notifications.summary.sessions"),
                &[("total", &duration(summary.work_minutes, language))],
            ),
            lines: summary
                .sessions
                .iter()
                .map(|session| {
                    format!("{}: {}", session.title, duration(session.minutes, language))
                })
                .collect(),
        });
    }
    if !summary.forgotten.is_empty() {
        parts.push(SummaryPart {
            title: language
                .text(key!("notifications.summary.forgotten"))
                .to_owned(),
            lines: summary.forgotten.clone(),
        });
    }
    parts
}

/// Minutes as "1 sa 35 dk".
pub fn duration(minutes: u32, language: Language) -> String {
    let (hours, rest) = (minutes / 60, minutes % 60);
    let hours_text = || {
        language.fill(
            key!("notifications.summary.hours"),
            &[("count", &hours.to_string())],
        )
    };
    let minutes_text = || {
        language.fill(
            key!("notifications.summary.minutes"),
            &[("count", &rest.to_string())],
        )
    };
    match (hours, rest) {
        (0, _) => minutes_text(),
        (_, 0) => hours_text(),
        _ => format!("{} {}", hours_text(), minutes_text()),
    }
}

/// "Görev", lowered as it stands inside a sentence: "bir görev için".
fn kind_of(kind: &str, language: Language) -> String {
    let name = if kind.starts_with("module:") {
        "module"
    } else {
        kind
    };
    Key::find(&format!("items.kinds.{name}"))
        .map(|key| language.lowercase(language.text(key)))
        .unwrap_or_default()
}

/// "1 Ara".
fn short_day(day: NaiveDate, language: Language) -> String {
    language.day_in_words(
        day,
        DayStyle {
            weekday: None,
            month: Width::Short,
            year: false,
        },
    )
}

#[cfg(test)]
mod tests;
