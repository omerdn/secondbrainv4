//! An item's members (PRD N2, G5, V5, T3.2.1): who is related to it and as what, the invitations
//! still waiting, and removing a member. Invitations themselves are [`crate::invitations`].
//!
//! Anyone who can view the item sees its members; only those who may share it (the owner, V5)
//! see the pending invitations and remove others. A member can always leave; the owner cannot.

use access::{Perms, Relation, RelationTuple};
use kernel::{AppError, FieldError, FieldErrorCode, ValidationErrors};
use serde::Serialize;
use ts_rs::TS;
use uuid::Uuid;

use crate::service::ItemsService;

fn internal(err: impl std::error::Error + Send + Sync + 'static) -> AppError {
    AppError::Internal(Box::new(err))
}

/// The owner removed someone from an item (BL2, V8, T4.3.8); published in the removal's
/// transaction. Leaving publishes nothing. The title is kept: the removed person no longer sees
/// the item, and the notification shows nothing else about it (V9).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct MemberRemoved {
    pub item_id: Uuid,
    pub item_title: String,
    pub removed_by: Uuid,
    pub user_id: Uuid,
}

impl kernel::DomainEvent for MemberRemoved {
    const EVENT_TYPE: &'static str = "item.member_removed";
}

/// What a member is to the item (N2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum MemberRole {
    Owner,
    Assignee,
    Editor,
    Watcher,
    Viewer,
}

impl MemberRole {
    const fn of(relation: Relation) -> Option<Self> {
        match relation {
            Relation::Owner => Some(Self::Owner),
            Relation::Assignee => Some(Self::Assignee),
            Relation::Watcher => Some(Self::Watcher),
            Relation::Editor => Some(Self::Editor),
            Relation::Viewer => Some(Self::Viewer),
            _ => None,
        }
    }
}

/// One person and their roles on the item, strongest first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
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
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct PendingMember {
    pub invitation_id: Uuid,
    pub user_id: Uuid,
    pub display_name: String,
    pub role: crate::invitations::InvitationRole,
}

/// `GET /items/{id}/members`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct ItemMembers {
    pub members: Vec<ItemMember>,
    pub pending: Vec<PendingMember>,
    /// Whether the caller may invite and remove others (V5).
    pub can_manage: bool,
    /// Items whose members follow this one (R14): whoever is added or removed here is added to
    /// or removed from these too. Only those the caller can view.
    pub synced_with: Vec<crate::synced::SyncedItem>,
}

impl ItemsService {
    /// Whether anyone besides the owner is a member of the item: a shared notebook shows an
    /// "ortak" badge (Y2, T3.4.1). Call it only for items the caller can view.
    ///
    /// # Errors
    /// [`AppError::Internal`] on database errors.
    pub async fn has_members(&self, item: Uuid) -> Result<bool, AppError> {
        let tuples = self
            .access
            .item_members(&self.pool, item)
            .await
            .map_err(internal)?;
        Ok(tuples
            .iter()
            .any(|t| t.relation() != Relation::Owner && MemberRole::of(t.relation()).is_some()))
    }

    /// The item's owner (a person) and assignees, with no caller: for background reads that act
    /// for the item's members (a shared routine's day). Never answer a request with this.
    ///
    /// # Errors
    /// [`AppError::Internal`] on database errors.
    pub async fn owner_and_assignees(
        &self,
        item: Uuid,
    ) -> Result<(Option<Uuid>, Vec<Uuid>), AppError> {
        let tuples = self
            .access
            .item_members(&self.pool, item)
            .await
            .map_err(internal)?;
        let owner = tuples
            .iter()
            .find(|t| t.relation() == Relation::Owner)
            .map(RelationTuple::subject_id);
        let mut assignees: Vec<Uuid> = tuples
            .iter()
            .filter(|t| t.relation() == Relation::Assignee)
            .map(RelationTuple::subject_id)
            .collect();
        assignees.sort_unstable();
        assignees.dedup();
        Ok((owner, assignees))
    }

    /// The item's members, and for its owner the pending invitations. Names come from
    /// `names`, which is given every id at once.
    ///
    /// # Errors
    /// [`AppError::NotFound`] when the caller cannot view the item, or [`AppError::Internal`].
    pub async fn members<F, Fut>(
        &self,
        actor: Uuid,
        item: Uuid,
        names: F,
    ) -> Result<ItemMembers, AppError>
    where
        F: FnOnce(Vec<Uuid>) -> Fut,
        Fut:
            std::future::Future<Output = Result<std::collections::HashMap<Uuid, String>, AppError>>,
    {
        self.require(actor, item, Perms::VIEW).await?;
        let can_manage = self
            .access
            .permissions()
            .check(&self.pool, actor, item, Perms::SHARE)
            .await
            .map_err(internal)?;
        let tuples = self
            .access
            .item_members(&self.pool, item)
            .await
            .map_err(internal)?;
        let via_goal = self
            .access
            .via_goal_only(&self.pool, item)
            .await
            .map_err(internal)?;
        let mut members: Vec<(Uuid, Vec<MemberRole>)> = Vec::new();
        for tuple in tuples {
            let Some(role) = MemberRole::of(tuple.relation()) else {
                continue;
            };
            match members
                .iter_mut()
                .find(|(user, _)| *user == tuple.subject_id())
            {
                Some((_, roles)) => roles.push(role),
                None => members.push((tuple.subject_id(), vec![role])),
            }
        }
        for (_, roles) in &mut members {
            roles.sort_unstable();
            roles.dedup();
        }
        members.sort_by(|a, b| a.1.first().cmp(&b.1.first()).then(a.0.cmp(&b.0)));
        let pending: Vec<(Uuid, Uuid, String)> = if can_manage {
            sqlx::query_as(
                "SELECT id, to_user, role FROM invitations
                 WHERE kind = 'item_member' AND object_id = $1 AND status = 'pending'
                 ORDER BY created_at, id",
            )
            .bind(item)
            .fetch_all(&self.pool)
            .await
            .map_err(internal)?
        } else {
            Vec::new()
        };
        let synced_with = self.visible_synced(actor, item).await.map_err(internal)?;
        let mut ids: Vec<Uuid> = members.iter().map(|(user, _)| *user).collect();
        ids.extend(pending.iter().map(|(_, user, _)| *user));
        let names = names(ids).await?;
        let name = |user: &Uuid| names.get(user).cloned().unwrap_or_default();
        Ok(ItemMembers {
            members: members
                .into_iter()
                .map(|(user_id, roles)| ItemMember {
                    display_name: name(&user_id),
                    via_goal: via_goal.contains(&user_id),
                    user_id,
                    roles,
                })
                .collect(),
            pending: pending
                .into_iter()
                .filter_map(|(invitation_id, user_id, role)| {
                    crate::invitations::InvitationRole::parse(&role).map(|role| PendingMember {
                        invitation_id,
                        display_name: name(&user_id),
                        user_id,
                        role,
                    })
                })
                .collect(),
            can_manage,
            synced_with,
        })
    }

    /// Adds `user` as a watcher of `item` because its owner approved a request for them (D10):
    /// no invitation, the owner's answer is the consent. Needs SHARE. Adding someone who is
    /// already a watcher changes nothing.
    ///
    /// # Errors
    /// [`AppError::NotFound`] when the caller cannot view the item, [`AppError::Forbidden`]
    /// without SHARE, [`AppError::Conflict`] for an item in the trash, or [`AppError::Internal`].
    pub async fn add_approved_watcher(
        &self,
        actor: Uuid,
        item: Uuid,
        user: Uuid,
    ) -> Result<(), AppError> {
        self.require(actor, item, Perms::SHARE).await?;
        if self
            .load(item)
            .await?
            .is_none_or(|item| item.deleted_at.is_some())
        {
            return Err(AppError::Conflict(
                "the item is in the trash; restore it first".into(),
            ));
        }
        let now = self.clock.now();
        let mut tx = self.pool.begin().await.map_err(internal)?;
        let added = self
            .access
            .grant(&mut tx, RelationTuple::new(item, Relation::Watcher, user))
            .await
            .map_err(internal)?;
        if added {
            let role = crate::invitations::InvitationRole::Watcher;
            let event = crate::activity::NewActivity {
                member: Some((user, role)),
                new_owner: None,
                ..crate::activity::NewActivity::new(
                    Some(actor),
                    item,
                    crate::activity::ActivityKind::for_role(role),
                )
            };
            crate::activity::record(&mut tx, now, event)
                .await
                .map_err(internal)?;
            self.touched(&mut tx, item, crate::touch::TouchAction::MemberJoined)
                .await
                .map_err(internal)?;
        }
        tx.commit().await.map_err(internal)
    }

    /// Removes `member` from the item: every role but ownership ends and access is recomputed
    /// (V8). The owner removes anyone (V5); a member removes only themselves (leaving).
    ///
    /// # Errors
    /// [`AppError::NotFound`] when the caller cannot view the item or `member` is not one,
    /// [`AppError::Forbidden`] for someone else's membership without the right to manage it,
    /// [`AppError::Validation`] for the owner or someone on it only through a goal (D9), or
    /// [`AppError::Internal`].
    pub async fn remove_member(
        &self,
        actor: Uuid,
        item: Uuid,
        member: Uuid,
    ) -> Result<(), AppError> {
        self.require(actor, item, Perms::VIEW).await?;
        if actor != member {
            self.require(actor, item, Perms::SHARE).await?;
        }
        let mut tx = self.pool.begin().await.map_err(internal)?;
        let tuples = self
            .access
            .item_members(&mut *tx, item)
            .await
            .map_err(internal)?;
        let theirs: Vec<RelationTuple> = tuples
            .into_iter()
            .filter(|tuple| tuple.subject_id() == member)
            .collect();
        if theirs
            .iter()
            .any(|tuple| tuple.relation() == Relation::Owner)
        {
            return Err(ValidationErrors::from(FieldError::new(
                "user_id",
                FieldErrorCode::Invalid,
                "the owner stays on the item",
            ))
            .into());
        }
        if theirs.is_empty() {
            return Err(AppError::NotFound);
        }
        let via_goal = self
            .access
            .via_goal_only(&mut *tx, item)
            .await
            .map_err(internal)?;
        if via_goal.contains(&member) {
            return Err(ValidationErrors::from(FieldError::new(
                "user_id",
                FieldErrorCode::Invalid,
                "they are on the item through a goal; remove them from the goal",
            ))
            .into());
        }
        for tuple in theirs {
            self.access.revoke(&mut tx, tuple).await.map_err(internal)?;
        }
        // R14: leaving or being removed from one synced item does the same on the others.
        self.revoke_on_synced(&mut tx, item, member)
            .await
            .map_err(internal)?;
        // The others see the member list change (T7.7.50); the one who left gets
        // `access.revoked` instead, as they can no longer view it.
        self.announce(&mut tx, item).await.map_err(internal)?;
        if actor != member {
            let title: String = sqlx::query_scalar("SELECT title FROM items WHERE id = $1")
                .bind(item)
                .fetch_one(&mut *tx)
                .await
                .map_err(internal)?;
            db::outbox::publish(
                &mut tx,
                &MemberRemoved {
                    item_id: item,
                    item_title: title,
                    removed_by: actor,
                    user_id: member,
                },
            )
            .await
            .map_err(internal)?;
        }
        tx.commit().await.map_err(internal)
    }
}
