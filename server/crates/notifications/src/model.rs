//! Notification DTOs (PRD BL1–BL3).

pub use contracts::notifications::{
    Channel, InvitationAnswer, Notification, NotificationKind, NotificationList,
    NotificationPayload, NotificationPreference, NotificationsQuery, SharingChangeKind,
    SummaryGoal, SummaryRoutine, SummarySession, UpdatePreferenceRequest, WeeklySummary,
};

/// Notifications in one page of the center.
pub const NOTIFICATION_PAGE: i64 = 50;

/// The channels of a type nobody changed: e-mail for invitations, which wait for an answer,
/// and summaries (BL1, T3.7.1).
#[must_use]
pub(crate) fn default_channels(kind: NotificationKind) -> Vec<Channel> {
    match kind {
        NotificationKind::Invitation => vec![Channel::InApp, Channel::Push, Channel::Email],
        NotificationKind::WeeklySummary => vec![Channel::InApp, Channel::Email],
        _ => vec![Channel::InApp, Channel::Push],
    }
}
