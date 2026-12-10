//! `PermissionService`: the only place other modules ask "may this user do that?" (ARCHITECTURE
//! §6.6, PRD V7, V11, T1.1.5). Reads the derived `item_access` cache; `preview` runs
//! `compute_access` as a what-if.

use std::collections::BTreeSet;
use std::sync::Arc;

use kernel::AppError;
use serde::Serialize;
use sqlx::{PgConnection, PgExecutor};
use ts_rs::TS;
use uuid::Uuid;

use crate::affected::Change;
use crate::compute::{AccessGraph, ItemAttrs, Reason, TeamVisibility, compute_access};
use crate::goal_link::{GoalLinkRefusal, GoalLinkRule, GoalSide, ItemSide, goal_link_rule};
use crate::model::{ObjectType, Perms, Relation, RelationTuple, SubjectType};
use crate::recompute::{AccessContext, Loader};
use crate::repo;

/// One permission, as the API names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "AccessPermission")]
pub enum Permission {
    View,
    Edit,
    Share,
    Link,
    Manage,
    Delete,
}

impl Permission {
    const ALL: [(Self, Perms); 6] = [
        (Self::View, Perms::VIEW),
        (Self::Edit, Perms::EDIT),
        (Self::Share, Perms::SHARE),
        (Self::Link, Perms::LINK),
        (Self::Manage, Perms::MANAGE),
        (Self::Delete, Perms::DELETE),
    ];

    /// The permissions in `perms`, in a fixed order.
    #[must_use]
    pub fn list(perms: Perms) -> Vec<Self> {
        Self::ALL
            .iter()
            .filter(|(_, p)| perms.contains(*p))
            .map(|(name, _)| *name)
            .collect()
    }
}

/// "Why am I seeing this?" (V11): what the user may do on an item and every path that grants it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, rename = "AccessExplanation")]
pub struct Explanation {
    pub permissions: Vec<Permission>,
    /// Owner, member roles, team role, notebook or link (with the linked item).
    pub reasons: Vec<Reason>,
}

/// Users who would gain access to one item if an action went ahead (V7).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, rename = "AccessPreviewItem")]
pub struct PreviewItem {
    pub item_id: Uuid,
    /// Users who cannot view the item now and could afterwards, sorted.
    pub new_viewers: Vec<Uuid>,
}

/// Read side of the access engine. Get one from [`crate::AccessEngine::permissions`].
pub struct PermissionService<C> {
    ctx: Arc<C>,
}

impl<C> Clone for PermissionService<C> {
    fn clone(&self) -> Self {
        Self {
            ctx: Arc::clone(&self.ctx),
        }
    }
}

impl<C: AccessContext> PermissionService<C> {
    pub(crate) fn new(ctx: Arc<C>) -> Self {
        Self { ctx }
    }

    /// Whether `user` has every permission in `perms` on `item`.
    ///
    /// # Errors
    /// Database errors.
    pub async fn check(
        &self,
        conn: impl PgExecutor<'_>,
        user: Uuid,
        item: Uuid,
        perms: Perms,
    ) -> sqlx::Result<bool> {
        Ok(repo::item_access(conn, item, user)
            .await?
            .is_some_and(|a| a.perms.contains(perms)))
    }

    /// Like [`Self::check`], as the error an endpoint returns: [`AppError::NotFound`] if the user
    /// cannot even view the item (its existence is not revealed, V9), [`AppError::Forbidden`] if
    /// they can view it but lack `perms`.
    ///
    /// # Errors
    /// As described, or [`AppError::Internal`] on database errors.
    pub async fn require(
        &self,
        conn: impl PgExecutor<'_>,
        user: Uuid,
        item: Uuid,
        perms: Perms,
    ) -> Result<(), AppError> {
        let access = repo::item_access(conn, item, user)
            .await
            .map_err(|err| AppError::Internal(Box::new(err)))?;
        match access {
            Some(a) if a.perms.contains(perms) => Ok(()),
            Some(a) if a.perms.contains(Perms::VIEW) => Err(AppError::Forbidden),
            _ => Err(AppError::NotFound),
        }
    }

    /// Ids of the items on which `user` has at least `required`, sorted. Listing queries in other
    /// modules filter by this set (or by the same rule in a JOIN through a future API).
    ///
    /// # Errors
    /// Database errors.
    pub async fn list_accessible(
        &self,
        conn: impl PgExecutor<'_>,
        user: Uuid,
        required: Perms,
    ) -> sqlx::Result<Vec<Uuid>> {
        repo::accessible_item_ids(conn, user, required).await
    }

    /// Users who can view `item` now, sorted: who a "something changed" event may go to.
    ///
    /// # Errors
    /// Database errors.
    pub async fn viewers(&self, conn: impl PgExecutor<'_>, item: Uuid) -> sqlx::Result<Vec<Uuid>> {
        repo::viewers(conn, item).await
    }

    /// Items `user` is an editor or viewer of in their own right, sorted: the notebooks and pages
    /// shared with them directly (V2, Y7), not what they reach through those.
    ///
    /// # Errors
    /// Database errors.
    pub async fn direct_memberships(
        &self,
        conn: &mut PgConnection,
        user: Uuid,
    ) -> sqlx::Result<Vec<Uuid>> {
        let mut items = Vec::new();
        for relation in [Relation::Editor, Relation::Viewer] {
            items.extend(
                repo::relations_of_subject(&mut *conn, SubjectType::User, user, Some(relation))
                    .await?
                    .into_iter()
                    .map(|tuple| tuple.object_id()),
            );
        }
        items.sort_unstable();
        items.dedup();
        Ok(items)
    }

    /// Which of `items` `user` can view and nobody else can, sorted (D8: what a goal only they
    /// are on may take).
    ///
    /// # Errors
    /// Database errors.
    pub async fn seen_only_by(
        &self,
        conn: impl PgExecutor<'_>,
        user: Uuid,
        items: &[Uuid],
    ) -> sqlx::Result<Vec<Uuid>> {
        repo::seen_only_by(conn, user, items).await
    }

    /// Why `user` can access `item`, or `None` if they cannot (V11).
    ///
    /// # Errors
    /// Database errors, or stored reasons this binary cannot read.
    pub async fn explain(
        &self,
        conn: impl PgExecutor<'_>,
        user: Uuid,
        item: Uuid,
    ) -> sqlx::Result<Option<Explanation>> {
        let Some(access) = repo::item_access(conn, item, user).await? else {
            return Ok(None);
        };
        let reasons: Vec<Reason> = serde_json::from_value(access.reasons)
            .map_err(|err| sqlx::Error::Decode(Box::new(err)))?;
        Ok(Some(Explanation {
            permissions: Permission::list(access.perms),
            reasons,
        }))
    }

    /// What setting `item`'s team visibility mode to `visibility` would do (V7, V12): the items
    /// whose viewers would grow, with the new viewers. Nothing is written; authorization (MANAGE)
    /// is the caller's job.
    ///
    /// # Errors
    /// Database errors.
    pub async fn preview_visibility(
        &self,
        conn: &mut PgConnection,
        item: Uuid,
        visibility: TeamVisibility,
    ) -> sqlx::Result<Vec<PreviewItem>> {
        let change = Change::Item(item);
        let mut loader = Loader::default();
        let affected = loader.affected(conn, &change).await?;
        loader.load_compute_inputs(conn, &affected).await?;
        loader.load_context(conn, &*self.ctx).await?;
        let before = &loader.graph;
        let mut after = before.clone();
        after.set_item(
            item,
            ItemAttrs {
                team_visibility: visibility,
                ..before.item(item)
            },
        );
        Ok(new_viewers(before, &after, &affected))
    }

    /// Which condition `actor` linking `item` to `goal` meets, or why it is refused (D8). The
    /// caller still checks the actor can see both items (V9).
    ///
    /// # Errors
    /// Database errors.
    pub async fn goal_link(
        &self,
        conn: &mut PgConnection,
        actor: Uuid,
        goal: Uuid,
        item: Uuid,
    ) -> sqlx::Result<Result<GoalLinkRule, GoalLinkRefusal>> {
        let goal_relations = repo::relations_of_object(&mut *conn, ObjectType::Item, goal).await?;
        let item_relations = repo::relations_of_object(&mut *conn, ObjectType::Item, item).await?;
        let users = |relations: &[RelationTuple], relation: Relation| -> BTreeSet<Uuid> {
            relations
                .iter()
                .filter(|tuple| tuple.relation() == relation)
                .map(RelationTuple::subject_id)
                .collect()
        };
        let team = |relations: &[RelationTuple]| {
            relations
                .iter()
                .any(|tuple| tuple.relation() == Relation::OwnedBy)
        };
        let goal_side = GoalSide {
            owner: users(&goal_relations, Relation::Owner).first().copied(),
            assignees: users(&goal_relations, Relation::Assignee),
            viewers: repo::viewers(&mut *conn, goal).await?.into_iter().collect(),
            team: team(&goal_relations),
        };
        let item_side = ItemSide {
            owner: users(&item_relations, Relation::Owner).first().copied(),
            viewers: repo::viewers(&mut *conn, item).await?.into_iter().collect(),
            team: team(&item_relations),
        };
        Ok(goal_link_rule(actor, &goal_side, &item_side))
    }

    /// What linking `item` to `goal` would open (V7, D9): under K1 or K3 the goal's members
    /// start watching the item, and whatever it opens to its watchers. Nothing is written. A
    /// link refused under D8 gives the refusal.
    ///
    /// # Errors
    /// Database errors.
    pub async fn preview_goal_link(
        &self,
        conn: &mut PgConnection,
        actor: Uuid,
        goal: Uuid,
        item: Uuid,
    ) -> sqlx::Result<Result<Vec<PreviewItem>, GoalLinkRefusal>> {
        let rule = match self.goal_link(conn, actor, goal, item).await? {
            Ok(rule) => rule,
            Err(refusal) => return Ok(Err(refusal)),
        };
        if !rule.shares_via_goal() {
            return Ok(Ok(Vec::new()));
        }
        let on_item = repo::relations_of_object(&mut *conn, ObjectType::Item, item).await?;
        let mut joining: BTreeSet<Uuid> =
            repo::relations_of_object(&mut *conn, ObjectType::Item, goal)
                .await?
                .into_iter()
                .filter(|tuple| {
                    matches!(
                        tuple.relation(),
                        Relation::Owner | Relation::Assignee | Relation::Watcher
                    )
                })
                .map(|tuple| tuple.subject_id())
                .collect();
        for tuple in &on_item {
            if tuple.relation() == Relation::Owner {
                joining.remove(&tuple.subject_id());
            }
        }
        let mut gained: std::collections::BTreeMap<Uuid, BTreeSet<Uuid>> =
            std::collections::BTreeMap::new();
        for user in joining {
            let tuple = RelationTuple::new(item, Relation::Watcher, user);
            for preview in self.preview(conn, tuple).await? {
                gained
                    .entry(preview.item_id)
                    .or_default()
                    .extend(preview.new_viewers);
            }
        }
        Ok(Ok(gained
            .into_iter()
            .map(|(item_id, users)| PreviewItem {
                item_id,
                new_viewers: users.into_iter().collect(),
            })
            .collect()))
    }

    /// What moving `page` from notebook `from` to notebook `to` would do (V7, Y8): who would
    /// gain access and who would lose it, item by item. Nothing is written; authorization (the
    /// page's owner) is the caller's job.
    ///
    /// # Errors
    /// Database errors.
    pub async fn preview_move(
        &self,
        conn: &mut PgConnection,
        page: Uuid,
        from: Uuid,
        to: Uuid,
    ) -> sqlx::Result<(Vec<PreviewItem>, Vec<PreviewItem>)> {
        let leaving = RelationTuple::new(page, Relation::InNotebook, from);
        let joining = RelationTuple::new(page, Relation::InNotebook, to);
        if from == to {
            return Ok((Vec::new(), Vec::new()));
        }
        let mut loader = Loader::default();
        let mut affected = loader.affected(conn, &Change::Relation(leaving)).await?;
        affected.extend(loader.affected(conn, &Change::Relation(joining)).await?);
        loader.load_compute_inputs(conn, &affected).await?;
        // Load what the new notebook brings in (its members), then compare with and without.
        loader.graph.add(joining);
        loader.load_compute_inputs(conn, &affected).await?;
        loader.load_context(conn, &*self.ctx).await?;
        let mut before = loader.graph.clone();
        before.remove(joining);
        before.add(leaving);
        let mut after = loader.graph;
        after.remove(leaving);
        Ok((
            new_viewers(&before, &after, &affected),
            new_viewers(&after, &before, &affected),
        ))
    }

    /// Who would gain access if `tuple` were added (linking a page, adding a member): every item
    /// whose viewers would grow, with the new viewers (V7). Nothing is written. Authorization of
    /// the action itself (V4, V5) is the caller's job, via [`Self::require`].
    ///
    /// # Errors
    /// Database errors.
    pub async fn preview(
        &self,
        conn: &mut PgConnection,
        tuple: RelationTuple,
    ) -> sqlx::Result<Vec<PreviewItem>> {
        let change = Change::Relation(tuple);
        let mut loader = Loader::default();
        let affected = loader.affected(conn, &change).await?;
        loader.load_compute_inputs(conn, &affected).await?;
        // The tuple's object is affected, so its relations are loaded now: an action that
        // already happened gives nobody new access.
        if loader.graph.contains(tuple) {
            return Ok(Vec::new());
        }
        // Load what the new relation brings in (e.g. the linked item's members), then compare
        // the graph with and without it.
        loader.graph.add(tuple);
        loader.load_compute_inputs(conn, &affected).await?;
        loader.load_context(conn, &*self.ctx).await?;
        let after = &loader.graph;
        let mut before = after.clone();
        before.remove(tuple);
        Ok(new_viewers(&before, after, &affected))
    }

    /// Who would view `page` once it is linked to `item` but still could not view `item` (V3: a
    /// linked item is not opened to the page's other viewers; the person linking is told so).
    /// Sorted; nothing is written. Authorization (V4) is the caller's job.
    ///
    /// # Errors
    /// Database errors.
    pub async fn link_blind_viewers(
        &self,
        conn: &mut PgConnection,
        page: Uuid,
        item: Uuid,
    ) -> sqlx::Result<Vec<Uuid>> {
        let tuple = RelationTuple::new(page, Relation::LinkedTo, item);
        let targets: BTreeSet<Uuid> = [page, item].into();
        let mut loader = Loader::default();
        loader.graph.add(tuple);
        loader.load_compute_inputs(conn, &targets).await?;
        loader.load_context(conn, &*self.ctx).await?;
        let see_item = viewers_of(&loader.graph, item);
        Ok(viewers_of(&loader.graph, page)
            .difference(&see_item)
            .copied()
            .collect())
    }
}

/// Everyone who may view `item` in `graph`.
fn viewers_of(graph: &AccessGraph, item: Uuid) -> BTreeSet<Uuid> {
    compute_access(graph, item)
        .into_iter()
        .filter(|(_, a)| a.perms.contains(Perms::VIEW))
        .map(|(user, _)| user)
        .collect()
}

/// For each of `items`, who views it in `after` but not in `before`; items nobody gains are
/// left out.
fn new_viewers(
    before: &AccessGraph,
    after: &AccessGraph,
    items: &BTreeSet<Uuid>,
) -> Vec<PreviewItem> {
    items
        .iter()
        .filter_map(|&item| {
            let gained: Vec<Uuid> = viewers_of(after, item)
                .difference(&viewers_of(before, item))
                .copied()
                .collect();
            (!gained.is_empty()).then_some(PreviewItem {
                item_id: item,
                new_viewers: gained,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn permissions_are_listed_in_order() {
        assert_eq!(
            Permission::list(Perms::DELETE | Perms::VIEW),
            [Permission::View, Permission::Delete]
        );
        assert!(Permission::list(Perms::NONE).is_empty());
        assert_eq!(Permission::list(Perms::ALL).len(), 6);
    }
}
