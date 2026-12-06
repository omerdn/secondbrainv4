//! Pending access (PRD D10, ADR-0029, T7.7.24). Someone who joins a goal after an item was
//! linked to it under K2 cannot see that item until its owner agrees: the owner gets a request,
//! and until they accept, the person sees the goal's total but not the item (V9). Only the
//! item's owner opens it to anyone (ADR-0029).

use access::Perms;
use chrono::{DateTime, Utc};
use db::outbox::Dispatcher;
use items::{InvitationAnswered, InvitationStatus, LinkDirection};
use kernel::{AppError, DomainEvent};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use crate::model::contributes;
use crate::service::GoalsService;

fn internal(err: impl std::error::Error + Send + Sync + 'static) -> AppError {
    AppError::Internal(Box::new(err))
}

/// Published when a request is made; the notification center asks the item's owner (D10).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GoalAccessRequested {
    pub request_id: Uuid,
    pub goal_id: Uuid,
    pub item_id: Uuid,
    pub user_id: Uuid,
    pub owner_id: Uuid,
}

impl DomainEvent for GoalAccessRequested {
    const EVENT_TYPE: &'static str = "goal.access_requested";
}

/// Published when the owner answers; a refusal tells whoever added the person to the goal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GoalAccessAnswered {
    pub request_id: Uuid,
    pub goal_id: Uuid,
    pub item_id: Uuid,
    pub user_id: Uuid,
    pub owner_id: Uuid,
    pub requested_by: Uuid,
    pub accepted: bool,
}

impl DomainEvent for GoalAccessAnswered {
    const EVENT_TYPE: &'static str = "goal.access_answered";
}

/// Someone on the goal who waits for the owner of a linked item (D10). Listed only for items the
/// caller can see, so nothing about a hidden item leaks (V9).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, rename = "GoalPendingAccess")]
pub struct PendingAccess {
    pub user_id: Uuid,
    pub item_id: Uuid,
}

/// A request as its owner reads it.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct AccessRequest {
    pub id: Uuid,
    pub goal_id: Uuid,
    pub item_id: Uuid,
    pub user_id: Uuid,
    pub requested_by: Uuid,
    pub status: String,
    pub created_at: DateTime<Utc>,
}

/// Turns a new goal member into requests for the items they cannot see (call from `app::run`).
pub fn register(dispatcher: &mut Dispatcher, goals: GoalsService) {
    dispatcher.subscribe(
        "goals.request-access-for-new-members",
        move |event: InvitationAnswered, _| {
            let goals = goals.clone();
            async move {
                if event.status == InvitationStatus::Accepted {
                    goals
                        .request_access(event.item_id, event.to_user, event.from_user)
                        .await?;
                }
                Ok(())
            }
        },
    );
}

impl GoalsService {
    /// Asks the owners of the goal's linked items that `user` cannot see to let them in (D10).
    /// `requested_by` added them to the goal; the items are those they see. A goal that is not
    /// one, or an item already visible, changes nothing; repeating it adds nothing.
    ///
    /// # Errors
    /// [`AppError::Internal`].
    pub async fn request_access(
        &self,
        goal: Uuid,
        user: Uuid,
        requested_by: Uuid,
    ) -> Result<(), AppError> {
        if crate::repo::get_goal(&self.pool, goal)
            .await
            .map_err(internal)?
            .is_none()
        {
            return Ok(());
        }
        let links = match self.items.links(requested_by, goal).await {
            Ok(links) => links,
            // The inviter no longer sees the goal: nothing to ask in their name.
            Err(AppError::NotFound) => return Ok(()),
            Err(err) => return Err(err),
        };
        let now = self.clock.now();
        for link in links {
            if link.direction != LinkDirection::Incoming || !contributes(&link.item.kind) {
                continue;
            }
            let item = link.item.id;
            if self
                .permissions
                .check(&self.pool, user, item, Perms::VIEW)
                .await
                .map_err(internal)?
            {
                continue;
            }
            // A team's item follows the team rules; nobody to ask (D8).
            let Some(owner) = self.items.owner_and_assignees(item).await?.0 else {
                continue;
            };
            if owner == user {
                continue;
            }
            let mut tx = self.pool.begin().await.map_err(internal)?;
            let id = kernel::Id::<()>::new_at(now).as_uuid();
            let inserted = sqlx::query(
                "INSERT INTO goal_access_requests
                     (id, goal_id, item_id, user_id, requested_by, created_at)
                 VALUES ($1, $2, $3, $4, $5, $6)
                 ON CONFLICT DO NOTHING",
            )
            .bind(id)
            .bind(goal)
            .bind(item)
            .bind(user)
            .bind(requested_by)
            .bind(now)
            .execute(&mut *tx)
            .await
            .map_err(internal)?
            .rows_affected()
                == 1;
            if inserted {
                db::outbox::publish(
                    &mut tx,
                    &GoalAccessRequested {
                        request_id: id,
                        goal_id: goal,
                        item_id: item,
                        user_id: user,
                        owner_id: owner,
                    },
                )
                .await
                .map_err(internal)?;
            }
            tx.commit().await.map_err(internal)?;
        }
        Ok(())
    }

    /// A request, for the owner of its item only (V9: anyone else gets not found).
    ///
    /// # Errors
    /// [`AppError::NotFound`] or [`AppError::Internal`].
    pub async fn access_request(&self, actor: Uuid, id: Uuid) -> Result<AccessRequest, AppError> {
        let request: AccessRequest = sqlx::query_as(
            "SELECT id, goal_id, item_id, user_id, requested_by, status, created_at
             FROM goal_access_requests WHERE id = $1",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(internal)?
        .ok_or(AppError::NotFound)?;
        let owner = match self.items.owner_and_assignees(request.item_id).await {
            Ok((owner, _)) => owner,
            Err(AppError::NotFound) => None,
            Err(err) => return Err(err),
        };
        if owner != Some(actor) {
            return Err(AppError::NotFound);
        }
        Ok(request)
    }

    /// The owner lets the person in (a watcher of the item) or refuses (D10). Answering again
    /// is a conflict.
    ///
    /// # Errors
    /// [`AppError::NotFound`] if it is not the caller's to answer, [`AppError::Conflict`] if it
    /// was answered, or as [`items::ItemsService::add_approved_watcher`].
    pub async fn answer_access_request(
        &self,
        actor: Uuid,
        id: Uuid,
        accept: bool,
    ) -> Result<(), AppError> {
        let request = self.access_request(actor, id).await?;
        if request.status != "pending" {
            return Err(AppError::Conflict(
                "this request was already answered".into(),
            ));
        }
        if accept {
            self.items
                .add_approved_watcher(actor, request.item_id, request.user_id)
                .await?;
        }
        let mut tx = self.pool.begin().await.map_err(internal)?;
        let updated = sqlx::query(
            "UPDATE goal_access_requests SET status = $2, answered_at = $3
             WHERE id = $1 AND status = 'pending'",
        )
        .bind(id)
        .bind(if accept { "accepted" } else { "declined" })
        .bind(self.clock.now())
        .execute(&mut *tx)
        .await
        .map_err(internal)?
        .rows_affected();
        if updated == 0 {
            return Err(AppError::Conflict(
                "this request was already answered".into(),
            ));
        }
        db::outbox::publish(
            &mut tx,
            &GoalAccessAnswered {
                request_id: id,
                goal_id: request.goal_id,
                item_id: request.item_id,
                user_id: request.user_id,
                owner_id: actor,
                requested_by: request.requested_by,
                accepted: accept,
            },
        )
        .await
        .map_err(internal)?;
        tx.commit().await.map_err(internal)
    }

    /// Who on `goal` waits for an item's owner, for items `actor` can see (D10, V9): open
    /// requests whose person is still on the goal and still cannot see the item.
    pub(crate) async fn pending_access(
        &self,
        actor: Uuid,
        goal: Uuid,
        visible_items: &[Uuid],
    ) -> Result<Vec<PendingAccess>, AppError> {
        let rows: Vec<(Uuid, Uuid)> = sqlx::query_as(
            "SELECT user_id, item_id FROM goal_access_requests
             WHERE goal_id = $1 AND status = 'pending' AND item_id = ANY($2)
             ORDER BY created_at, id",
        )
        .bind(goal)
        .bind(visible_items)
        .fetch_all(&self.pool)
        .await
        .map_err(internal)?;
        let mut pending = Vec::new();
        for (user_id, item_id) in rows {
            if user_id == actor {
                continue;
            }
            let on_goal = self
                .permissions
                .check(&self.pool, user_id, goal, Perms::VIEW)
                .await
                .map_err(internal)?;
            let sees = self
                .permissions
                .check(&self.pool, user_id, item_id, Perms::VIEW)
                .await
                .map_err(internal)?;
            if on_goal && !sees {
                pending.push(PendingAccess { user_id, item_id });
            }
        }
        Ok(pending)
    }
}
