//! Notifications made from other modules' outbox events (T2.8.1). Each handler reads what it
//! shows through the owning module's service (ADR-0007) and passes the event id, so a
//! redelivery makes nothing new.

use db::outbox::{Dispatcher, HandlerError};
use finance::SubscriptionRenewalDue;
use identity::IdentityService;
use items::{
    InvitationAnswered, InvitationCreated, InvitationStatus, ItemsService, MemberRemoved,
    OwnershipTransferred, ReactionAdded,
};
use routines::reminders::RoutineReminderDue;
use social::{FriendRequestSent, Nudged};
use tasks::SubtaskAssigned;

use crate::model::{InvitationAnswer, NotificationPayload, SharingChangeKind};
use crate::service::{AnsweredInvitation, Notifications};

/// Subscribes the notification center to the events it turns into notifications (call from
/// `app::run`).
pub fn register(
    dispatcher: &mut Dispatcher,
    notifications: Notifications,
    items: ItemsService,
    identity: IdentityService,
) {
    let reminders = notifications.clone();
    let (answers, answer_items, answer_names) =
        (notifications.clone(), items.clone(), identity.clone());
    let renewals = notifications.clone();
    let (nudges, nudge_names) = (notifications.clone(), identity.clone());
    let (requests, request_names) = (notifications.clone(), identity.clone());
    let (assignments, assignment_items, assignment_names) =
        (notifications.clone(), items.clone(), identity.clone());
    let (team_assignments, team_assignment_items, team_assignment_names) =
        (notifications.clone(), items.clone(), identity.clone());
    let (removals, removal_names) = (notifications.clone(), identity.clone());
    let (owners, owner_items, owner_names) =
        (notifications.clone(), items.clone(), identity.clone());
    let (reactions, reaction_items, reaction_names) =
        (notifications.clone(), items.clone(), identity.clone());
    dispatcher.subscribe(
        "notifications.invitation",
        move |event: InvitationCreated, stored| {
            let (notifications, items, identity) =
                (notifications.clone(), items.clone(), identity.clone());
            async move {
                let boxed = |err: kernel::AppError| Box::new(err) as HandlerError;
                // Still pending: one answered or expired before delivery needs no notification.
                let pending = items
                    .pending_invitations(event.to_user)
                    .await
                    .map_err(boxed)?;
                let Some(invitation) = pending.into_iter().find(|i| i.id == event.invitation_id)
                else {
                    return Ok(());
                };
                let from_name = identity
                    .display_names(&[event.from_user])
                    .await
                    .map_err(boxed)?
                    .remove(&event.from_user)
                    .unwrap_or_default();
                let template = crate::email::Template::Invitation {
                    from_name: from_name.clone(),
                    item_kind: invitation.item_kind.clone(),
                    item_title: invitation.item_title.clone(),
                    role: invitation.role.as_str().to_owned(),
                };
                let payload = NotificationPayload::Invitation {
                    invitation_id: invitation.id,
                    item_id: invitation.item_id,
                    item_kind: invitation.item_kind,
                    item_title: invitation.item_title,
                    from_user: invitation.from_user,
                    from_name,
                    role: invitation.role,
                    answer: None,
                };
                notifications
                    .deliver(event.to_user, &payload, stored.id)
                    .await
                    .map_err(boxed)?;
                // BL1: an invitation waits for an answer, so it may also go by e-mail (BL3).
                notifications
                    .queue_email(
                        event.to_user,
                        crate::model::NotificationKind::Invitation,
                        template,
                        stored.id,
                    )
                    .await
                    .map_err(boxed)?;
                Ok(())
            }
        },
    );
    // BL2, BL4 (T7.7.2): the answer replaces the invitee's buttons; a decline tells the inviter,
    // while they still see the item (V9).
    dispatcher.subscribe(
        "notifications.invitation-answered",
        move |event: InvitationAnswered, stored| {
            let (notifications, items, identity) =
                (answers.clone(), answer_items.clone(), answer_names.clone());
            async move {
                let boxed = |err: kernel::AppError| Box::new(err) as HandlerError;
                let answer = match event.status {
                    InvitationStatus::Accepted => InvitationAnswer::Accepted,
                    InvitationStatus::Declined => InvitationAnswer::Declined,
                    InvitationStatus::Expired => InvitationAnswer::Expired,
                    InvitationStatus::Pending => return Ok(()),
                };
                notifications
                    .mark_answered(
                        event.to_user,
                        AnsweredInvitation::Item(event.invitation_id),
                        answer,
                    )
                    .await
                    .map_err(boxed)?;
                if answer != InvitationAnswer::Declined {
                    return Ok(());
                }
                let item = match items.get(event.from_user, event.item_id).await {
                    Ok(item) => item,
                    Err(kernel::AppError::NotFound) => return Ok(()),
                    Err(err) => return Err(boxed(err)),
                };
                let from_name = identity
                    .display_names(&[event.to_user])
                    .await
                    .map_err(boxed)?
                    .remove(&event.to_user)
                    .unwrap_or_default();
                let payload = NotificationPayload::InvitationDeclined {
                    item_id: item.id,
                    item_kind: item.kind,
                    item_title: item.title,
                    from_user: event.to_user,
                    from_name,
                };
                notifications
                    .deliver(event.from_user, &payload, stored.id)
                    .await
                    .map_err(boxed)?;
                Ok(())
            }
        },
    );
    {
        dispatcher.subscribe(
            "notifications.routine-reminder",
            move |event: RoutineReminderDue, stored| {
                let notifications = reminders.clone();
                async move {
                    let payload = NotificationPayload::RoutineReminder {
                        routine_id: event.routine_id,
                        title: event.title,
                        local_date: event.local_date,
                        time: event.time,
                    };
                    notifications
                        .deliver(event.user_id, &payload, stored.id)
                        .await
                        .map_err(|err| Box::new(err) as HandlerError)?;
                    Ok(())
                }
            },
        );
    }
    dispatcher.subscribe(
        "notifications.subscription-reminder",
        move |event: SubscriptionRenewalDue, stored| {
            let notifications = renewals.clone();
            async move {
                let payload = NotificationPayload::SubscriptionReminder {
                    subscription_id: event.subscription_id,
                    title: event.title,
                    amount: event.amount.to_string(),
                    renewal_date: event.renewal_date,
                };
                notifications
                    .deliver(event.user_id, &payload, stored.id)
                    .await
                    .map_err(|err| Box::new(err) as HandlerError)?;
                Ok(())
            }
        },
    );
    dispatcher.subscribe(
        "notifications.reaction",
        move |event: ReactionAdded, stored| {
            let (notifications, items, identity) = (
                reactions.clone(),
                reaction_items.clone(),
                reaction_names.clone(),
            );
            async move {
                let boxed = |err: kernel::AppError| Box::new(err) as HandlerError;
                // V9: someone who can no longer see the item learns nothing about it.
                let item = match items.get(event.to_user, event.item_id).await {
                    Ok(item) => item,
                    Err(kernel::AppError::NotFound) => return Ok(()),
                    Err(err) => return Err(boxed(err)),
                };
                let from_name = identity
                    .display_names(&[event.from_user])
                    .await
                    .map_err(boxed)?
                    .remove(&event.from_user)
                    .unwrap_or_default();
                let payload = NotificationPayload::Reaction {
                    activity_id: event.activity_id,
                    item_id: item.id,
                    item_kind: item.kind,
                    item_title: item.title,
                    from_user: event.from_user,
                    from_name,
                    emoji: event.emoji,
                    activity_kind: Some(event.activity_kind),
                };
                notifications
                    .deliver(event.to_user, &payload, stored.id)
                    .await
                    .map_err(boxed)?;
                Ok(())
            }
        },
    );
    // A friend request has its own list in the app; it only adds an e-mail (BL1, T3.7.1).
    dispatcher.subscribe(
        "notifications.friend-request-email",
        move |event: FriendRequestSent, stored| {
            let (notifications, identity) = (requests.clone(), request_names.clone());
            async move {
                let boxed = |err: kernel::AppError| Box::new(err) as HandlerError;
                let from_name = identity
                    .display_names(&[event.from_user])
                    .await
                    .map_err(boxed)?
                    .remove(&event.from_user)
                    .unwrap_or_default();
                notifications
                    .queue_email(
                        event.to_user,
                        crate::model::NotificationKind::Invitation,
                        crate::email::Template::FriendRequest { from_name },
                        stored.id,
                    )
                    .await
                    .map_err(boxed)?;
                Ok(())
            }
        },
    );
    // BL2 (T4.3.7): someone assigned the user to a subtask. Only while they still see the task
    // (V9): the title comes from the item as they see it now.
    dispatcher.subscribe(
        "notifications.assignment",
        move |event: SubtaskAssigned, stored| {
            let (notifications, items, identity) = (
                assignments.clone(),
                assignment_items.clone(),
                assignment_names.clone(),
            );
            async move {
                let boxed = |err: kernel::AppError| Box::new(err) as HandlerError;
                let item = match items.get(event.user_id, event.task_id).await {
                    Ok(item) => item,
                    Err(kernel::AppError::NotFound) => return Ok(()),
                    Err(err) => return Err(boxed(err)),
                };
                let from_name = identity
                    .display_names(&[event.assigned_by])
                    .await
                    .map_err(boxed)?
                    .remove(&event.assigned_by)
                    .unwrap_or_default();
                let payload = NotificationPayload::Assignment {
                    item_id: item.id,
                    item_kind: item.kind,
                    item_title: item.title,
                    subtask_title: Some(event.subtask_title),
                    from_user: event.assigned_by,
                    from_name,
                };
                notifications
                    .deliver(event.user_id, &payload, stored.id)
                    .await
                    .map_err(boxed)?;
                Ok(())
            }
        },
    );
    // BL2, TK2 (T5.1.8): a teammate chose the user for a team item. Only while they still see it
    // (V9): the title comes from the item as they see it now.
    {
        let (notifications, items, identity) = (
            team_assignments,
            team_assignment_items,
            team_assignment_names,
        );
        dispatcher.subscribe(
            "notifications.team-assignment",
            move |event: items::TeamMemberAdded, stored| {
                let (notifications, items, identity) =
                    (notifications.clone(), items.clone(), identity.clone());
                async move {
                    let boxed = |err: kernel::AppError| Box::new(err) as HandlerError;
                    let item = match items.get(event.user_id, event.item_id).await {
                        Ok(item) => item,
                        Err(kernel::AppError::NotFound) => return Ok(()),
                        Err(err) => return Err(boxed(err)),
                    };
                    let from_name = identity
                        .display_names(&[event.assigned_by])
                        .await
                        .map_err(boxed)?
                        .remove(&event.assigned_by)
                        .unwrap_or_default();
                    let payload = NotificationPayload::Assignment {
                        item_id: item.id,
                        item_kind: item.kind,
                        item_title: item.title,
                        subtask_title: None,
                        from_user: event.assigned_by,
                        from_name,
                    };
                    notifications
                        .deliver(event.user_id, &payload, stored.id)
                        .await
                        .map_err(boxed)?;
                    Ok(())
                }
            },
        );
    }
    // T4.3.8: removed from an item. The person no longer sees it: only its title is told (V9).
    dispatcher.subscribe(
        "notifications.member-removed",
        move |event: MemberRemoved, stored| {
            let (notifications, identity) = (removals.clone(), removal_names.clone());
            async move {
                let boxed = |err: kernel::AppError| Box::new(err) as HandlerError;
                let from_name = identity
                    .display_names(&[event.removed_by])
                    .await
                    .map_err(boxed)?
                    .remove(&event.removed_by)
                    .unwrap_or_default();
                let payload = NotificationPayload::SharingChange {
                    change: SharingChangeKind::Removed,
                    item_id: None,
                    item_title: event.item_title,
                    from_user: event.removed_by,
                    from_name,
                };
                notifications
                    .deliver(event.user_id, &payload, stored.id)
                    .await
                    .map_err(boxed)?;
                Ok(())
            }
        },
    );
    // T4.3.8: became the owner, while still seeing the item.
    dispatcher.subscribe(
        "notifications.ownership",
        move |event: OwnershipTransferred, stored| {
            let (notifications, items, identity) =
                (owners.clone(), owner_items.clone(), owner_names.clone());
            async move {
                let boxed = |err: kernel::AppError| Box::new(err) as HandlerError;
                let item = match items.get(event.to_user, event.item_id).await {
                    Ok(item) => item,
                    Err(kernel::AppError::NotFound) => return Ok(()),
                    Err(err) => return Err(boxed(err)),
                };
                let from_name = identity
                    .display_names(&[event.from_user])
                    .await
                    .map_err(boxed)?
                    .remove(&event.from_user)
                    .unwrap_or_default();
                let payload = NotificationPayload::SharingChange {
                    change: SharingChangeKind::BecameOwner,
                    item_id: Some(item.id),
                    item_title: item.title,
                    from_user: event.from_user,
                    from_name,
                };
                notifications
                    .deliver(event.to_user, &payload, stored.id)
                    .await
                    .map_err(boxed)?;
                Ok(())
            }
        },
    );
    dispatcher.subscribe("notifications.nudge", move |event: Nudged, stored| {
        let (notifications, identity) = (nudges.clone(), nudge_names.clone());
        async move {
            let boxed = |err: kernel::AppError| Box::new(err) as HandlerError;
            let from_name = identity
                .display_names(&[event.from_user])
                .await
                .map_err(boxed)?
                .remove(&event.from_user)
                .unwrap_or_default();
            let payload = NotificationPayload::Nudge {
                from_user: event.from_user,
                from_name,
            };
            notifications
                .deliver(event.to_user, &payload, stored.id)
                .await
                .map_err(boxed)?;
            Ok(())
        }
    });
}

/// TK2 (T5.1.1): a team invitation becomes the invited person's notification, while it is
/// still waiting (call from `app::run`).
pub fn register_teams(
    dispatcher: &mut Dispatcher,
    notifications: Notifications,
    teams: teams::TeamsService,
    identity: IdentityService,
) {
    let (answers, answer_teams, answer_names) =
        (notifications.clone(), teams.clone(), identity.clone());
    dispatcher.subscribe(
        "notifications.team-invitation",
        move |event: teams::TeamInvitationCreated, stored| {
            let (notifications, teams, identity) =
                (notifications.clone(), teams.clone(), identity.clone());
            async move {
                let boxed = |err: kernel::AppError| Box::new(err) as HandlerError;
                // Answered (declined) before delivery: nothing to tell.
                let pending = teams.invitations(event.to_user).await.map_err(boxed)?;
                let Some(invitation) = pending.into_iter().find(|i| i.team_id == event.team_id)
                else {
                    return Ok(());
                };
                let from_name = identity
                    .display_names(&[event.from_user])
                    .await
                    .map_err(boxed)?
                    .remove(&event.from_user)
                    .unwrap_or_default();
                let payload = NotificationPayload::TeamInvitation {
                    team_id: invitation.team_id,
                    team_name: invitation.team_name,
                    role: invitation.role,
                    from_user: event.from_user,
                    from_name,
                    answer: None,
                };
                notifications
                    .deliver(event.to_user, &payload, stored.id)
                    .await
                    .map_err(boxed)?;
                Ok(())
            }
        },
    );
    // BL2, BL4 (T7.7.2): the answer replaces the buttons; a decline tells the inviter while they
    // are still in the team.
    dispatcher.subscribe(
        "notifications.team-invitation-answered",
        move |event: teams::TeamInvitationAnswered, stored| {
            let (notifications, teams, identity) =
                (answers.clone(), answer_teams.clone(), answer_names.clone());
            async move {
                let boxed = |err: kernel::AppError| Box::new(err) as HandlerError;
                let answer = if event.joined {
                    InvitationAnswer::Accepted
                } else {
                    InvitationAnswer::Declined
                };
                notifications
                    .mark_answered(
                        event.user_id,
                        AnsweredInvitation::Team(event.team_id),
                        answer,
                    )
                    .await
                    .map_err(boxed)?;
                let Some(inviter) = event.invited_by.filter(|_| !event.joined) else {
                    return Ok(());
                };
                let team_name = match teams.name_for(inviter, event.team_id).await {
                    Ok(name) => name,
                    Err(kernel::AppError::NotFound) => return Ok(()),
                    Err(err) => return Err(boxed(err)),
                };
                let from_name = identity
                    .display_names(&[event.user_id])
                    .await
                    .map_err(boxed)?
                    .remove(&event.user_id)
                    .unwrap_or_default();
                let payload = NotificationPayload::TeamInvitationDeclined {
                    team_id: event.team_id,
                    team_name,
                    from_user: event.user_id,
                    from_name,
                };
                notifications
                    .deliver(inviter, &payload, stored.id)
                    .await
                    .map_err(boxed)?;
                Ok(())
            }
        },
    );
}

/// W10 (T7.7.6): an invitation to a shared work session becomes the friend's notification,
/// while it is still waiting (call from `app::run`).
/// D10 (T7.7.24): asks an item's owner to let a new member of a goal see it, and tells whoever
/// added that member when the owner says no.
pub fn register_goals(
    dispatcher: &mut Dispatcher,
    notifications: Notifications,
    items: ItemsService,
    identity: IdentityService,
) {
    let (answers, answer_items, answer_names) =
        (notifications.clone(), items.clone(), identity.clone());
    dispatcher.subscribe(
        "notifications.goal-access-request",
        move |event: goals::GoalAccessRequested, stored| {
            let (notifications, items, identity) =
                (notifications.clone(), items.clone(), identity.clone());
            async move {
                let boxed = |err: kernel::AppError| Box::new(err) as HandlerError;
                let item = match items.get(event.owner_id, event.item_id).await {
                    Ok(item) => item,
                    Err(kernel::AppError::NotFound) => return Ok(()),
                    Err(err) => return Err(boxed(err)),
                };
                let goal_title = match items.get(event.owner_id, event.goal_id).await {
                    Ok(goal) => Some(goal.title),
                    Err(kernel::AppError::NotFound) => None,
                    Err(err) => return Err(boxed(err)),
                };
                let user_name = identity
                    .display_names(&[event.user_id])
                    .await
                    .map_err(boxed)?
                    .remove(&event.user_id)
                    .unwrap_or_default();
                let payload = NotificationPayload::GoalAccessRequest {
                    request_id: event.request_id,
                    goal_id: event.goal_id,
                    goal_title,
                    item_id: item.id,
                    item_kind: item.kind,
                    item_title: item.title,
                    user_id: event.user_id,
                    user_name,
                    answer: None,
                };
                notifications
                    .deliver(event.owner_id, &payload, stored.id)
                    .await
                    .map_err(boxed)?;
                Ok(())
            }
        },
    );
    dispatcher.subscribe(
        "notifications.goal-access-answered",
        move |event: goals::GoalAccessAnswered, stored| {
            let (notifications, items, identity) =
                (answers.clone(), answer_items.clone(), answer_names.clone());
            async move {
                let boxed = |err: kernel::AppError| Box::new(err) as HandlerError;
                let answer = if event.accepted {
                    InvitationAnswer::Accepted
                } else {
                    InvitationAnswer::Declined
                };
                notifications
                    .mark_answered(
                        event.owner_id,
                        AnsweredInvitation::GoalAccess(event.request_id),
                        answer,
                    )
                    .await
                    .map_err(boxed)?;
                if event.accepted || event.requested_by == event.owner_id {
                    return Ok(());
                }
                // V9: whoever added the person learns of it only while they see the item.
                let item = match items.get(event.requested_by, event.item_id).await {
                    Ok(item) => item,
                    Err(kernel::AppError::NotFound) => return Ok(()),
                    Err(err) => return Err(boxed(err)),
                };
                let mut names = identity
                    .display_names(&[event.user_id, event.owner_id])
                    .await
                    .map_err(boxed)?;
                let payload = NotificationPayload::GoalAccessDeclined {
                    item_id: item.id,
                    item_kind: item.kind,
                    item_title: item.title,
                    user_id: event.user_id,
                    user_name: names.remove(&event.user_id).unwrap_or_default(),
                    owner_id: event.owner_id,
                    owner_name: names.remove(&event.owner_id).unwrap_or_default(),
                };
                notifications
                    .deliver(event.requested_by, &payload, stored.id)
                    .await
                    .map_err(boxed)?;
                Ok(())
            }
        },
    );
}

pub fn register_sessions(
    dispatcher: &mut Dispatcher,
    notifications: Notifications,
    sessions: sessions::WorkSessions,
    identity: IdentityService,
) {
    dispatcher.subscribe(
        "notifications.session-invitation",
        move |event: sessions::SessionInvited, stored| {
            let (notifications, sessions, identity) =
                (notifications.clone(), sessions.clone(), identity.clone());
            async move {
                let boxed = |err: kernel::AppError| Box::new(err) as HandlerError;
                // Joined, or the session closed, before delivery: nothing to tell.
                let pending = sessions.invitations(event.to_user).await.map_err(boxed)?;
                if !pending.iter().any(|i| i.session_id == event.session_id) {
                    return Ok(());
                }
                let from_name = identity
                    .display_names(&[event.from_user])
                    .await
                    .map_err(boxed)?
                    .remove(&event.from_user)
                    .unwrap_or_default();
                let payload = NotificationPayload::SessionInvitation {
                    session_id: event.session_id,
                    from_user: event.from_user,
                    from_name,
                };
                notifications
                    .deliver(event.to_user, &payload, stored.id)
                    .await
                    .map_err(boxed)?;
                Ok(())
            }
        },
    );
}
