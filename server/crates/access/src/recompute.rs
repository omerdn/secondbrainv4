//! Recompute of `item_access` after relation changes (ARCHITECTURE §6.1, §6.4, PRD V8, T1.1.3,
//! T1.1.4). Domain modules call [`AccessEngine::grant`], [`AccessEngine::revoke`] and
//! [`AccessEngine::recompute`]; they never write the access tables themselves (ADR-0007).
//!
//! Small affected sets are recomputed in the caller's transaction. Above
//! [`AccessConfig::sync_limit`] items, removals still apply synchronously and only the widening is
//! left to an [`ExpandAccess`] job. `compute_access` is monotone in the relations, so a granted
//! relation only widens access and a revoked one only narrows it.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::future::Future;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use crate::affected::{Change, affected_items, changed_team, changed_user, compute_inputs};
use crate::compute::{AccessGraph, ItemAttrs, RolePolicy, compute_access};
use crate::events::AccessRevoked;
use crate::model::{ObjectType, Perms, Relation, RelationTuple, SubjectType};
use crate::repo::{self, AccessEntry};

/// Facts other modules own that `compute_access` needs: item attributes (`items`) and team role
/// matrices (`teams`). They are loaded through this interface, never with SQL on their tables.
pub trait AccessContext: Send + Sync + 'static {
    /// Attributes of `items`; missing items use [`ItemAttrs::default`].
    fn item_attrs(
        &self,
        conn: &mut PgConnection,
        items: &[Uuid],
    ) -> impl Future<Output = sqlx::Result<HashMap<Uuid, ItemAttrs>>> + Send;

    /// Role matrices of `teams`; missing teams use [`RolePolicy::default`].
    fn team_policies(
        &self,
        conn: &mut PgConnection,
        teams: &[Uuid],
    ) -> impl Future<Output = sqlx::Result<HashMap<Uuid, RolePolicy>>> + Send;
}

/// Defaults for every item and team: used until the `items` (T1.2.1) and `teams` (T5.1.x)
/// modules provide their own context.
#[derive(Debug, Clone, Copy, Default)]
pub struct DefaultAccessContext;

impl AccessContext for DefaultAccessContext {
    async fn item_attrs(
        &self,
        _conn: &mut PgConnection,
        _items: &[Uuid],
    ) -> sqlx::Result<HashMap<Uuid, ItemAttrs>> {
        Ok(HashMap::new())
    }

    async fn team_policies(
        &self,
        _conn: &mut PgConnection,
        _teams: &[Uuid],
    ) -> sqlx::Result<HashMap<Uuid, RolePolicy>> {
        Ok(HashMap::new())
    }
}

/// Tuning of the recompute (`ACCESS_SYNC_LIMIT`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AccessConfig {
    /// Largest affected set whose widening is applied synchronously (§6.4 step 2).
    pub sync_limit: usize,
}

impl AccessConfig {
    pub const DEFAULT_SYNC_LIMIT: usize = 500;
}

impl Default for AccessConfig {
    fn default() -> Self {
        Self {
            sync_limit: Self::DEFAULT_SYNC_LIMIT,
        }
    }
}

/// What a recompute did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recomputed {
    /// Every affected item, sorted.
    pub affected: Vec<Uuid>,
    /// `true` if widening was left to an [`ExpandAccess`] job (removals are always applied).
    pub deferred: bool,
}

/// Which way a change can move access.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Direction {
    /// A relation was added: access can only grow.
    Widen,
    /// A relation was removed: access can only shrink.
    Narrow,
    /// Attributes or a role matrix changed: either way.
    Mixed,
}

/// Background job finishing a deferred widening (`access.expand`). It recomputes the affected
/// items from the current state, so running it twice, late or after a retry is harmless.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExpandAccess {
    change: ChangeDto,
}

impl jobs::Job for ExpandAccess {
    const KIND: &'static str = "access.expand";
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum ChangeDto {
    Relation {
        object_id: Uuid,
        relation: String,
        subject_id: Uuid,
    },
    Item {
        item_id: Uuid,
    },
    Team {
        team_id: Uuid,
    },
}

impl From<Change> for ChangeDto {
    fn from(change: Change) -> Self {
        match change {
            Change::Relation(t) => Self::Relation {
                object_id: t.object_id(),
                relation: t.relation().as_str().to_owned(),
                subject_id: t.subject_id(),
            },
            Change::Item(item_id) => Self::Item { item_id },
            Change::Team(team_id) => Self::Team { team_id },
        }
    }
}

impl ChangeDto {
    fn into_change(self) -> Option<Change> {
        Some(match self {
            Self::Relation {
                object_id,
                relation,
                subject_id,
            } => Change::Relation(RelationTuple::new(
                object_id,
                Relation::parse(&relation)?,
                subject_id,
            )),
            Self::Item { item_id } => Change::Item(item_id),
            Self::Team { team_id } => Change::Team(team_id),
        })
    }
}

/// The access engine: relation writes and `item_access` recompute.
pub struct AccessEngine<C> {
    ctx: Arc<C>,
    config: AccessConfig,
}

impl<C> Clone for AccessEngine<C> {
    fn clone(&self) -> Self {
        Self {
            ctx: Arc::clone(&self.ctx),
            config: self.config,
        }
    }
}

impl<C: AccessContext> AccessEngine<C> {
    pub fn new(ctx: C, config: AccessConfig) -> Self {
        Self {
            ctx: Arc::new(ctx),
            config,
        }
    }

    #[must_use]
    pub fn context(&self) -> &C {
        &self.ctx
    }

    /// The read side: permission checks, listing, explanations and previews.
    #[must_use]
    pub fn permissions(&self) -> crate::PermissionService<C> {
        crate::PermissionService::new(Arc::clone(&self.ctx))
    }

    /// Adds a relation and recomputes the affected items. Returns `false` (and recomputes nothing)
    /// if the relation already existed. Call it inside the transaction that makes the domain
    /// change.
    ///
    /// # Errors
    /// Database errors.
    pub async fn grant(&self, conn: &mut PgConnection, tuple: RelationTuple) -> sqlx::Result<bool> {
        if !repo::insert_relation(&mut *conn, &tuple).await? {
            return Ok(false);
        }
        self.run(conn, Change::Relation(tuple), Direction::Widen)
            .await?;
        self.sync_dependents(conn, tuple).await?;
        Ok(true)
    }

    /// Removes a relation and recomputes the affected items; access that came through it drops
    /// immediately, whatever the size of the affected set (V8, V10). Returns `false` (and
    /// recomputes nothing) if the relation did not exist. Call it inside the transaction that makes
    /// the domain change.
    ///
    /// # Errors
    /// Database errors.
    pub async fn revoke(
        &self,
        conn: &mut PgConnection,
        tuple: RelationTuple,
    ) -> sqlx::Result<bool> {
        if !repo::delete_relation(&mut *conn, &tuple).await? {
            return Ok(false);
        }
        self.run(conn, Change::Relation(tuple), Direction::Narrow)
            .await?;
        self.sync_dependents(conn, tuple).await?;
        Ok(true)
    }

    /// Marks `item` as linked to `goal` under K1 or K3 (D8, D9): every member of the goal but
    /// the item's owner watches it through the goal, now and whenever someone joins the goal.
    /// Call it inside the transaction that links them.
    ///
    /// # Errors
    /// Database errors.
    pub async fn share_via_goal(
        &self,
        conn: &mut PgConnection,
        item: Uuid,
        goal: Uuid,
    ) -> sqlx::Result<()> {
        repo::insert_relation(
            &mut *conn,
            &RelationTuple::new(item, Relation::GoalShared, goal),
        )
        .await?;
        self.sync_goal_item(conn, item, goal).await
    }

    /// Ends what [`Self::share_via_goal`] began, when the link goes (D9): memberships through
    /// the goal drop, direct ones stay.
    ///
    /// # Errors
    /// Database errors.
    pub async fn unshare_via_goal(
        &self,
        conn: &mut PgConnection,
        item: Uuid,
        goal: Uuid,
    ) -> sqlx::Result<()> {
        repo::delete_relation(
            &mut *conn,
            &RelationTuple::new(item, Relation::GoalShared, goal),
        )
        .await?;
        self.sync_goal_item(conn, item, goal).await
    }

    /// Who watches `item` through a goal, and through which: `(user, goal)` (D9).
    ///
    /// # Errors
    /// Database errors.
    pub async fn via_goal_members(
        &self,
        conn: impl sqlx::PgExecutor<'_>,
        item: Uuid,
    ) -> sqlx::Result<Vec<(Uuid, Uuid)>> {
        Ok(repo::via_goal_rows(conn, item)
            .await?
            .into_iter()
            .filter(|(object, _, _)| *object == item)
            .map(|(_, user, goal)| (user, goal))
            .collect())
    }

    /// People on `item` only through goals (D9): while they stay on the goal they cannot be
    /// removed from the item, nor leave it.
    ///
    /// # Errors
    /// Database errors.
    pub async fn via_goal_only(
        &self,
        conn: impl sqlx::PgExecutor<'_>,
        item: Uuid,
    ) -> sqlx::Result<Vec<Uuid>> {
        repo::via_goal_only(conn, item).await
    }

    /// Brings the memberships through `goal` on `item` in line with the goal's members: every
    /// person on the goal but the item's owner while the item is shared through it, nobody
    /// otherwise (D9).
    async fn sync_goal_item(
        &self,
        conn: &mut PgConnection,
        item: Uuid,
        goal: Uuid,
    ) -> sqlx::Result<()> {
        let on_item = repo::relations_of_object(&mut *conn, ObjectType::Item, item).await?;
        let shared = on_item.contains(&RelationTuple::new(item, Relation::GoalShared, goal));
        let owners: HashSet<Uuid> = on_item
            .iter()
            .filter(|tuple| tuple.relation() == Relation::Owner)
            .map(RelationTuple::subject_id)
            .collect();
        let desired: HashSet<Uuid> = if shared {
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
                .filter(|user| !owners.contains(user))
                .collect()
        } else {
            HashSet::new()
        };
        let existing: HashSet<Uuid> = repo::via_goal_rows(&mut *conn, item)
            .await?
            .into_iter()
            .filter(|(object, _, via)| *object == item && *via == goal)
            .map(|(_, user, _)| user)
            .collect();
        let mut added: Vec<Uuid> = desired.difference(&existing).copied().collect();
        added.sort_unstable();
        for user in added {
            if repo::insert_via_goal(&mut *conn, item, user, goal).await? {
                let tuple = RelationTuple::new(item, Relation::Watcher, user);
                self.run(conn, Change::Relation(tuple), Direction::Widen)
                    .await?;
            }
        }
        let mut dropped: Vec<Uuid> = existing.difference(&desired).copied().collect();
        dropped.sort_unstable();
        for user in dropped {
            if repo::delete_via_goal(&mut *conn, item, user, goal).await? {
                let tuple = RelationTuple::new(item, Relation::Watcher, user);
                self.run(conn, Change::Relation(tuple), Direction::Narrow)
                    .await?;
            }
        }
        Ok(())
    }

    /// After a person's role on an item changed: if it is a goal, the items shared through it
    /// follow its members; if it is shared through goals and its owner changed, the owner no
    /// longer watches it through them (D9).
    async fn sync_dependents(
        &self,
        conn: &mut PgConnection,
        tuple: RelationTuple,
    ) -> sqlx::Result<()> {
        if tuple.object_type() != ObjectType::Item || tuple.subject_type() != SubjectType::User {
            return Ok(());
        }
        let object = tuple.object_id();
        let shared = repo::relations_of_subject(
            &mut *conn,
            SubjectType::Item,
            object,
            Some(Relation::GoalShared),
        )
        .await?;
        for marker in shared {
            self.sync_goal_item(conn, marker.object_id(), object)
                .await?;
        }
        if tuple.relation() == Relation::Owner {
            let goals: Vec<Uuid> = repo::relations_of_object(&mut *conn, ObjectType::Item, object)
                .await?
                .into_iter()
                .filter(|t| t.relation() == Relation::GoalShared)
                .map(|t| t.subject_id())
                .collect();
            for goal in goals {
                self.sync_goal_item(conn, object, goal).await?;
            }
        }
        Ok(())
    }

    /// The people related to `item` directly (owner, assignees, watchers, notebook members),
    /// in relation order. For member lists; access itself is read with `PermissionService`.
    ///
    /// # Errors
    /// Database errors.
    pub async fn item_members(
        &self,
        conn: impl sqlx::PgExecutor<'_>,
        item: Uuid,
    ) -> sqlx::Result<Vec<RelationTuple>> {
        Ok(repo::relations_of_object(conn, ObjectType::Item, item)
            .await?
            .into_iter()
            .filter(|tuple| {
                matches!(
                    tuple.relation(),
                    Relation::Owner
                        | Relation::Assignee
                        | Relation::Watcher
                        | Relation::Editor
                        | Relation::Viewer
                )
            })
            .fold(Vec::new(), |mut unique, tuple| {
                // A role held both directly and through a goal is listed once.
                if !unique.contains(&tuple) {
                    unique.push(tuple);
                }
                unique
            }))
    }

    /// The people related to `item` directly, each relation with when it was made, oldest
    /// first: who has been a member longest (HS2).
    ///
    /// # Errors
    /// Database errors.
    pub async fn item_members_since(
        &self,
        conn: impl sqlx::PgExecutor<'_>,
        item: Uuid,
    ) -> sqlx::Result<Vec<(RelationTuple, chrono::DateTime<chrono::Utc>)>> {
        let mut seen = HashSet::new();
        Ok(repo::user_relations_since(conn, item)
            .await?
            .into_iter()
            .filter(|(tuple, _)| {
                matches!(
                    tuple.relation(),
                    Relation::Owner
                        | Relation::Assignee
                        | Relation::Watcher
                        | Relation::Editor
                        | Relation::Viewer
                )
            })
            // A role held both directly and through a goal is listed once, from its first.
            .filter(|(tuple, _)| seen.insert(*tuple))
            .collect())
    }

    /// Every relation whose subject is the person `user` (items and teams): what they are
    /// related to, e.g. to end it all when the account is deleted (HS2).
    ///
    /// # Errors
    /// Database errors.
    pub async fn relations_of_user(
        &self,
        conn: impl sqlx::PgExecutor<'_>,
        user: Uuid,
    ) -> sqlx::Result<Vec<RelationTuple>> {
        repo::relations_of_subject(conn, SubjectType::User, user, None).await
    }

    /// The items owned by `team` (`owned_by` relations to it), e.g. to drop someone's direct
    /// relations to them when they leave the team (TK7).
    ///
    /// # Errors
    /// Database errors.
    pub async fn items_of_team(
        &self,
        conn: impl sqlx::PgExecutor<'_>,
        team: Uuid,
    ) -> sqlx::Result<Vec<Uuid>> {
        Ok(
            repo::relations_of_subject(conn, SubjectType::Team, team, Some(Relation::OwnedBy))
                .await?
                .into_iter()
                .map(|tuple| tuple.object_id())
                .collect(),
        )
    }

    /// The pages of a notebook (`in_notebook` relations to it).
    ///
    /// # Errors
    /// Database errors.
    pub async fn pages_of(
        &self,
        conn: impl sqlx::PgExecutor<'_>,
        notebook: Uuid,
    ) -> sqlx::Result<Vec<Uuid>> {
        Ok(repo::relations_of_subject(
            conn,
            SubjectType::Item,
            notebook,
            Some(Relation::InNotebook),
        )
        .await?
        .into_iter()
        .map(|tuple| tuple.object_id())
        .collect())
    }

    /// A team's item-level role policy: the stored one, else the defaults (TK3).
    ///
    /// # Errors
    /// Database errors.
    pub async fn team_policy(
        &self,
        conn: &mut PgConnection,
        team: Uuid,
    ) -> sqlx::Result<RolePolicy> {
        Ok(repo::team_policies(&mut *conn, &[team])
            .await?
            .into_iter()
            .next()
            .map_or_else(RolePolicy::default, |(_, policy)| policy))
    }

    /// Stores a team's item-level role policy and recomputes its items: access that the new
    /// matrix takes away drops at once (TK3, V8). Call it inside the transaction of the change.
    ///
    /// # Errors
    /// Database errors.
    pub async fn set_team_policy(
        &self,
        conn: &mut PgConnection,
        team: Uuid,
        policy: RolePolicy,
    ) -> sqlx::Result<()> {
        repo::set_team_policy(&mut *conn, team, &policy).await?;
        self.run(conn, Change::Team(team), Direction::Mixed).await?;
        Ok(())
    }

    /// Removes every relation of a permanently deleted item, as object or subject, and
    /// recomputes what depended on it (pages linked to it, pages in it). Its former viewers are
    /// announced with `access.revoked`. Call it inside the transaction that deletes the item.
    ///
    /// # Errors
    /// Database errors.
    pub async fn remove_item(&self, conn: &mut PgConnection, item: Uuid) -> sqlx::Result<()> {
        // Memberships through a goal on the item, or through the item when it is a goal (D9).
        for (object, user, goal) in repo::via_goal_rows(&mut *conn, item).await? {
            if repo::delete_via_goal(&mut *conn, object, user, goal).await? {
                let tuple = RelationTuple::new(object, Relation::Watcher, user);
                self.run(conn, Change::Relation(tuple), Direction::Narrow)
                    .await?;
            }
        }
        let mut tuples = repo::relations_of_object(&mut *conn, ObjectType::Item, item).await?;
        tuples.extend(repo::relations_of_subject(&mut *conn, SubjectType::Item, item, None).await?);
        for tuple in tuples {
            self.revoke(conn, tuple).await?;
        }
        Ok(())
    }

    /// Recomputes the items affected by a change that is not a relation: [`Change::Item`]
    /// (visibility mode) or [`Change::Team`] (role matrix). Must run inside the transaction that
    /// made the change. A relation passed here is treated as possibly widening and narrowing.
    ///
    /// # Errors
    /// Database errors.
    pub async fn recompute(
        &self,
        conn: &mut PgConnection,
        change: Change,
    ) -> sqlx::Result<Recomputed> {
        self.run(conn, change, Direction::Mixed).await
    }

    /// Runs an [`ExpandAccess`] job: a full recompute of the change in its own transaction.
    ///
    /// # Errors
    /// Database errors, or a payload naming a relation this binary does not know.
    pub async fn expand(
        &self,
        pool: &PgPool,
        job: ExpandAccess,
    ) -> Result<Recomputed, jobs::HandlerError> {
        let change = job
            .change
            .into_change()
            .ok_or("access.expand: unknown relation in payload")?;
        let mut tx = pool.begin().await?;
        let done = self.run_full(&mut tx, change).await?;
        tx.commit().await?;
        Ok(done)
    }

    /// Registers the [`ExpandAccess`] handler on `worker`.
    pub fn register(&self, worker: &mut jobs::Worker, pool: PgPool) {
        let engine = self.clone();
        worker.register(move |job: ExpandAccess, _| {
            let engine = engine.clone();
            let pool = pool.clone();
            async move {
                let done = engine.expand(&pool, job).await?;
                tracing::info!(
                    items = done.affected.len(),
                    "deferred access expansion applied"
                );
                Ok(())
            }
        });
    }

    async fn run(
        &self,
        conn: &mut PgConnection,
        change: Change,
        direction: Direction,
    ) -> sqlx::Result<Recomputed> {
        lock(conn).await?;
        let mut loader = Loader::default();
        let affected = loader.affected(conn, &change).await?;
        let only = changed_user(&change);
        if affected.len() <= self.config.sync_limit || direction == Direction::Narrow {
            loader
                .write(conn, &*self.ctx, &affected, Write::Replace, only)
                .await?;
            return Ok(Recomputed {
                affected: affected.into_iter().collect(),
                deferred: false,
            });
        }
        if direction == Direction::Mixed {
            loader
                .write(conn, &*self.ctx, &affected, Write::Restrict, only)
                .await?;
        }
        let job = ExpandAccess {
            change: change.into(),
        };
        jobs::enqueue(conn, &job, jobs::EnqueueOptions::default())
            .await
            .map_err(|err| sqlx::Error::Protocol(format!("enqueue access.expand: {err}")))?;
        Ok(Recomputed {
            affected: affected.into_iter().collect(),
            deferred: true,
        })
    }

    async fn run_full(&self, conn: &mut PgConnection, change: Change) -> sqlx::Result<Recomputed> {
        lock(conn).await?;
        let mut loader = Loader::default();
        let affected = loader.affected(conn, &change).await?;
        loader
            .write(
                conn,
                &*self.ctx,
                &affected,
                Write::Replace,
                changed_user(&change),
            )
            .await?;
        Ok(Recomputed {
            affected: affected.into_iter().collect(),
            deferred: false,
        })
    }
}

/// Recomputes are serialized per database schema with a transaction-scoped advisory lock, so each
/// one reads every relation change committed before it and none leaves stale access behind.
async fn lock(conn: &mut PgConnection) -> sqlx::Result<()> {
    sqlx::query("SELECT pg_advisory_xact_lock(hashtext(current_schema() || '.access_recompute'))")
        .execute(conn)
        .await
        .map(|_| ())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Write {
    /// Store the computed access as is.
    Replace,
    /// Only remove what is no longer granted; never add (the widening comes later).
    Restrict,
}

/// Loads just enough of the relation graph from the database, level by level, driven by the pure
/// functions that decide what is needed.
#[derive(Default)]
pub(crate) struct Loader {
    pub(crate) graph: AccessGraph,
    forward_loaded: HashSet<(ObjectType, Uuid)>,
    reverse_loaded: HashSet<Uuid>,
}

impl Loader {
    fn add(&mut self, tuples: Vec<RelationTuple>) {
        for tuple in tuples {
            self.graph.add(tuple);
        }
    }

    /// Loads reverse edges until the affected set stops growing.
    pub(crate) async fn affected(
        &mut self,
        conn: &mut PgConnection,
        change: &Change,
    ) -> sqlx::Result<BTreeSet<Uuid>> {
        let team = changed_team(change);
        loop {
            let affected = affected_items(&self.graph, change);
            let missing: Vec<Uuid> = team
                .into_iter()
                .chain(affected.iter().copied())
                .filter(|id| self.reverse_loaded.insert(*id))
                .collect();
            if missing.is_empty() {
                return Ok(affected);
            }
            let tuples = repo::dependent_relations(&mut *conn, &missing).await?;
            self.add(tuples);
        }
    }

    /// Loads what `compute_access` reads for `items`, computes and stores it: every user's rows,
    /// or only `only`'s when the change was one of that user's relations (T5.2.9).
    async fn write(
        &mut self,
        conn: &mut PgConnection,
        ctx: &impl AccessContext,
        items: &BTreeSet<Uuid>,
        mode: Write,
        only: Option<Uuid>,
    ) -> sqlx::Result<()> {
        self.load_compute_inputs(conn, items).await?;
        self.load_context(conn, ctx).await?;
        if let Some(user) = only {
            return self.write_user(conn, items, mode, user).await;
        }
        for &item in items {
            let entries: Vec<AccessEntry> = compute_access(&self.graph, item)
                .into_iter()
                .map(|(user_id, access)| AccessEntry {
                    item_id: item,
                    user_id,
                    perms: access.perms,
                    reasons: serde_json::to_value(&access.reasons).unwrap_or_default(),
                })
                .collect();
            let before = repo::viewers(&mut *conn, item).await?;
            match mode {
                Write::Replace => repo::replace_item_access(conn, item, &entries).await?,
                Write::Restrict => repo::restrict_item_access(conn, item, &entries).await?,
            }
            // V10: whoever could view the item and no longer can is announced, so open
            // subscriptions end. Restrict keeps (before ∩ new) viewers: the same set is lost.
            let lost: Vec<Uuid> = before
                .into_iter()
                .filter(|user| {
                    !entries
                        .iter()
                        .any(|e| e.user_id == *user && e.perms.contains(Perms::VIEW))
                })
                .collect();
            if !lost.is_empty() {
                let event = AccessRevoked {
                    item_id: item,
                    user_ids: lost,
                };
                db::outbox::publish(conn, &event).await.map_err(|err| {
                    sqlx::Error::Protocol(format!("publish access.revoked: {err}"))
                })?;
            }
        }
        Ok(())
    }

    /// [`Self::write`] for one user: their access on each of `items` is computed and their rows
    /// written in a few statements, whatever the size of the set. Everyone else's access cannot
    /// have changed: `compute_access` grants each user from their own relations only.
    async fn write_user(
        &self,
        conn: &mut PgConnection,
        items: &BTreeSet<Uuid>,
        mode: Write,
        user: Uuid,
    ) -> sqlx::Result<()> {
        let entries: Vec<AccessEntry> = items
            .iter()
            .filter_map(|&item| {
                compute_access(&self.graph, item)
                    .remove(&user)
                    .map(|access| AccessEntry {
                        item_id: item,
                        user_id: user,
                        perms: access.perms,
                        reasons: serde_json::to_value(&access.reasons).unwrap_or_default(),
                    })
            })
            .collect();
        let ids: Vec<Uuid> = items.iter().copied().collect();
        let before: HashSet<Uuid> = repo::viewable_by(&mut *conn, user, &ids)
            .await?
            .into_iter()
            .collect();
        match mode {
            Write::Replace => repo::replace_user_access(conn, user, &ids, &entries).await?,
            Write::Restrict => repo::restrict_user_access(conn, user, &ids, &entries).await?,
        }
        // V10: one event per item the user can no longer view, as the full write publishes.
        let still: HashSet<Uuid> = entries
            .iter()
            .filter(|e| e.perms.contains(Perms::VIEW))
            .map(|e| e.item_id)
            .collect();
        for &item in items {
            if before.contains(&item) && !still.contains(&item) {
                let event = AccessRevoked {
                    item_id: item,
                    user_ids: vec![user],
                };
                db::outbox::publish(conn, &event).await.map_err(|err| {
                    sqlx::Error::Protocol(format!("publish access.revoked: {err}"))
                })?;
            }
        }
        Ok(())
    }

    /// Loads forward edges until everything `compute_access` reads for `items` is present.
    pub(crate) async fn load_compute_inputs(
        &mut self,
        conn: &mut PgConnection,
        items: &BTreeSet<Uuid>,
    ) -> sqlx::Result<()> {
        loop {
            let missing: Vec<(ObjectType, Uuid)> =
                compute_inputs(&self.graph, items.iter().copied())
                    .into_iter()
                    .filter(|object| self.forward_loaded.insert(*object))
                    .collect();
            if missing.is_empty() {
                return Ok(());
            }
            let tuples = repo::relations_of_objects(&mut *conn, &missing).await?;
            self.add(tuples);
        }
    }

    pub(crate) async fn load_context(
        &mut self,
        conn: &mut PgConnection,
        ctx: &impl AccessContext,
    ) -> sqlx::Result<()> {
        let mut items: Vec<Uuid> = Vec::new();
        let mut teams: Vec<Uuid> = Vec::new();
        for (object_type, id) in &self.forward_loaded {
            match object_type {
                ObjectType::Item => items.push(*id),
                ObjectType::Team => teams.push(*id),
            }
        }
        items.sort_unstable();
        teams.sort_unstable();
        for (item, attrs) in ctx.item_attrs(conn, &items).await? {
            self.graph.set_item(item, attrs);
        }
        for (team, policy) in ctx.team_policies(conn, &teams).await? {
            self.graph.set_team_policy(team, policy);
        }
        // Matrices the team's admin edited (T5.1.2) win over the context's.
        for (team, policy) in repo::team_policies(&mut *conn, &teams).await? {
            self.graph.set_team_policy(team, policy);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn change_payload_round_trips() {
        let tuple = RelationTuple::new(Uuid::nil(), Relation::TeamManager, Uuid::max());
        for change in [
            Change::Relation(tuple),
            Change::Item(Uuid::nil()),
            Change::Team(Uuid::max()),
        ] {
            let job = ExpandAccess {
                change: change.into(),
            };
            let json = serde_json::to_value(&job).unwrap_or_default();
            let back: ExpandAccess = serde_json::from_value(json).unwrap_or_else(|e| panic!("{e}"));
            assert_eq!(back.change.into_change(), Some(change));
        }
        let unknown = ChangeDto::Relation {
            object_id: Uuid::nil(),
            relation: "future".into(),
            subject_id: Uuid::nil(),
        };
        assert_eq!(unknown.into_change(), None);
        assert_eq!(AccessConfig::default().sync_limit, 500);
    }
}
