//! `ItemsService`: create, read, update, archive, trash, restore and purge (PRD N1–N4, V6,
//! T1.2.1). Every authorization goes through `access::PermissionService`.

use std::sync::Arc;

use chrono::{DateTime, Duration, Utc};
use db::PgPool;
use kernel::{AppError, SharedClock};
use sqlx::{FromRow, PgConnection};
use uuid::Uuid;

use access::{AccessEngine, Perms, Relation, RelationTuple};

use crate::activity::{self, ActivityKind, NewActivity};
use crate::context::ItemsAccessContext;
use crate::invitations::{NoSharing, SharingPolicy};
use crate::model::{Item, ItemChanges, ListState, NewItem, Owner};
use crate::team_items::{NoTeams, TeamDirectory, TeamVisibilityMode};
use crate::touch::{self, TouchAction};

/// How long an item stays in the trash before it is purged (N4).
pub const TRASH_RETENTION: Duration = Duration::days(30);

/// Most items one list returns; filters and paging come with T1.2.7.
pub const LIST_LIMIT: i64 = 500;

/// Items purged per batch of the daily job.
const PURGE_BATCH: i64 = 200;

pub(crate) const COLUMNS: &str = "id, kind, title, description, owner_user_id, owner_team_id, team_visibility, \
                       created_by, created_at, updated_at, last_touched_at, archived_at, deleted_at";

#[derive(FromRow)]
pub(crate) struct ItemRow {
    id: Uuid,
    kind: String,
    title: String,
    description: Option<String>,
    owner_user_id: Option<Uuid>,
    owner_team_id: Option<Uuid>,
    team_visibility: Option<String>,
    created_by: Uuid,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
    last_touched_at: DateTime<Utc>,
    archived_at: Option<DateTime<Utc>>,
    deleted_at: Option<DateTime<Utc>>,
}

impl From<ItemRow> for Item {
    fn from(row: ItemRow) -> Self {
        let owner = match (row.owner_user_id, row.owner_team_id) {
            (Some(user_id), _) => Owner::User { user_id },
            (None, Some(team_id)) => Owner::Team { team_id },
            // Excluded by items_owner_check.
            (None, None) => Owner::User {
                user_id: row.created_by,
            },
        };
        Self {
            id: row.id,
            kind: row.kind,
            title: row.title,
            description: row.description,
            owner,
            team_visibility: row
                .team_visibility
                .as_deref()
                .and_then(TeamVisibilityMode::parse),
            created_by: row.created_by,
            created_at: row.created_at,
            updated_at: row.updated_at,
            last_touched_at: row.last_touched_at,
            archived_at: row.archived_at,
            deleted_at: row.deleted_at,
        }
    }
}

/// The permission a list in `state` needs, and its SQL condition on `items`.
pub(crate) const fn state_filter(state: ListState) -> (Perms, &'static str) {
    match state {
        ListState::Active => (Perms::VIEW, "deleted_at IS NULL AND archived_at IS NULL"),
        ListState::Archived => (
            Perms::VIEW,
            "deleted_at IS NULL AND archived_at IS NOT NULL",
        ),
        ListState::Trash => (Perms::DELETE, "deleted_at IS NOT NULL"),
    }
}

fn internal(err: impl std::error::Error + Send + Sync + 'static) -> AppError {
    AppError::Internal(Box::new(err))
}

/// Shared handle; cheap to clone.
#[derive(Clone)]
pub struct ItemsService {
    pub(crate) pool: PgPool,
    pub(crate) clock: SharedClock,
    pub(crate) access: AccessEngine<ItemsAccessContext>,
    pub(crate) sharing: Arc<dyn SharingPolicy>,
    pub(crate) teams: Arc<dyn TeamDirectory>,
    pub(crate) protected: Arc<dyn crate::invitations::ProtectedItems>,
    pub(crate) modules: crate::modules::ModuleRegistry,
    /// Sends `item.changed` to an item's viewers (T7.7.50).
    pub(crate) notifier: realtime::Notifier,
}

impl ItemsService {
    pub fn new(pool: PgPool, clock: SharedClock, access: AccessEngine<ItemsAccessContext>) -> Self {
        Self {
            pool,
            clock,
            access,
            sharing: Arc::new(NoSharing),
            teams: Arc::new(NoTeams),
            protected: Arc::new(crate::invitations::NothingProtected),
            modules: crate::modules::ModuleRegistry::default(),
            notifier: realtime::Notifier::default(),
        }
    }

    /// Replaces the V1 check. Without this, every invitation is refused ([`NoSharing`]).
    #[must_use]
    pub fn with_sharing(mut self, sharing: Arc<dyn SharingPolicy>) -> Self {
        self.sharing = sharing;
        self
    }

    /// Replaces where `item.changed` goes; the default is the app's notification channel.
    #[must_use]
    pub fn with_notifier(mut self, notifier: realtime::Notifier) -> Self {
        self.notifier = notifier;
        self
    }

    /// Items that cannot be trashed or transferred (Y7: default notebooks).
    #[must_use]
    pub fn with_protected(
        mut self,
        protected: Arc<dyn crate::invitations::ProtectedItems>,
    ) -> Self {
        self.protected = protected;
        self
    }

    /// Replaces the team directory (TK3). Without this, nobody may create team items ([`NoTeams`]).
    #[must_use]
    pub fn with_teams(mut self, teams: Arc<dyn TeamDirectory>) -> Self {
        self.teams = teams;
        self
    }

    /// Creates a personal item owned by `actor`; the owner relation is written in the same
    /// transaction (N1).
    ///
    /// # Errors
    /// [`AppError::Internal`] on database errors.
    pub async fn create(&self, actor: Uuid, new: NewItem) -> Result<Item, AppError> {
        let mut tx = self.pool.begin().await.map_err(internal)?;
        let item = self.create_in(&mut tx, actor, new).await?;
        tx.commit().await.map_err(internal)?;
        Ok(item)
    }

    /// [`Self::create`] inside the caller's transaction, for modules whose detail row must exist
    /// together with the item.
    ///
    /// # Errors
    /// [`AppError::Internal`] on database errors.
    pub async fn create_in(
        &self,
        conn: &mut sqlx::PgConnection,
        actor: Uuid,
        new: NewItem,
    ) -> Result<Item, AppError> {
        self.create_owned_in(conn, actor, actor, new).await
    }

    /// [`Self::create_in`] for an item `actor` creates on behalf of `owner`, e.g. a page in
    /// someone else's notebook belongs to the notebook's owner (PRD Y5). The caller checks that
    /// `actor` may do so.
    ///
    /// # Errors
    /// [`AppError::Internal`] on database errors.
    pub async fn create_owned_in(
        &self,
        conn: &mut sqlx::PgConnection,
        actor: Uuid,
        owner: Uuid,
        new: NewItem,
    ) -> Result<Item, AppError> {
        self.require_module_on(conn, &new.kind, Some(owner), None)
            .await?;
        let now = self.clock.now();
        let id = kernel::Id::<()>::new_at(now).as_uuid();
        let row = sqlx::query_as::<_, ItemRow>(sqlx::AssertSqlSafe(format!(
            "INSERT INTO items (id, kind, title, description, owner_user_id, created_by,
                                created_at, updated_at, last_touched_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $7, $7)
             RETURNING {COLUMNS}"
        )))
        .bind(id)
        .bind(&new.kind)
        .bind(&new.title)
        .bind(&new.description)
        .bind(owner)
        .bind(actor)
        .bind(now)
        .fetch_one(&mut *conn)
        .await
        .map_err(internal)?;
        self.access
            .grant(&mut *conn, RelationTuple::new(id, Relation::Owner, owner))
            .await
            .map_err(internal)?;
        let event = NewActivity::new(Some(actor), id, ActivityKind::Created);
        activity::record(&mut *conn, now, event)
            .await
            .map_err(internal)?;
        self.announce(conn, id).await.map_err(internal)?;
        Ok(row.into())
    }

    /// The items among `ids` that `actor` may view, in the order of `ids`; the others are left
    /// out without a trace (V9).
    ///
    /// # Errors
    /// [`AppError::Internal`] on database errors.
    pub async fn visible_items(&self, actor: Uuid, ids: &[Uuid]) -> Result<Vec<Item>, AppError> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let visible = self
            .access
            .permissions()
            .list_accessible(&self.pool, actor, Perms::VIEW)
            .await
            .map_err(internal)?;
        let rows = sqlx::query_as::<_, ItemRow>(sqlx::AssertSqlSafe(format!(
            "SELECT {COLUMNS} FROM items WHERE id = ANY($1) AND id = ANY($2)"
        )))
        .bind(ids)
        .bind(&visible)
        .fetch_all(&self.pool)
        .await
        .map_err(internal)?;
        let mut by_id: std::collections::HashMap<Uuid, Item> = rows
            .into_iter()
            .map(|row| {
                let item: Item = row.into();
                (item.id, item)
            })
            .collect();
        Ok(ids.iter().filter_map(|id| by_id.remove(id)).collect())
    }

    /// Active items among `ids`, with no caller: for background jobs that act for the items'
    /// owners (routine reminders). Never answer a request with this.
    ///
    /// # Errors
    /// [`AppError::Internal`] on database errors.
    pub async fn active_items_for_jobs(&self, ids: &[Uuid]) -> Result<Vec<Item>, AppError> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let rows = sqlx::query_as::<_, ItemRow>(sqlx::AssertSqlSafe(format!(
            "SELECT {COLUMNS} FROM items
             WHERE id = ANY($1) AND deleted_at IS NULL AND archived_at IS NULL"
        )))
        .bind(ids)
        .fetch_all(&self.pool)
        .await
        .map_err(internal)?;
        Ok(rows.into_iter().map(Item::from).collect())
    }

    /// The item, if `actor` may view it; otherwise [`AppError::NotFound`] (V9).
    ///
    /// # Errors
    /// [`AppError::NotFound`], or [`AppError::Internal`] on database errors.
    pub async fn get(&self, actor: Uuid, id: Uuid) -> Result<Item, AppError> {
        self.require(actor, id, Perms::VIEW).await?;
        self.load(id).await?.ok_or(AppError::NotFound)
    }

    /// Items `actor` can view in `state`, newest first ([`ListState::Trash`]: those they may
    /// delete, i.e. restore).
    ///
    /// # Errors
    /// [`AppError::Internal`] on database errors.
    pub async fn list(&self, actor: Uuid, state: ListState) -> Result<Vec<Item>, AppError> {
        self.list_where(actor, state, None).await
    }

    /// [`Self::list`], optionally limited to items carrying `tag`. The caller checks that the
    /// tag is visible to `actor`.
    pub(crate) async fn list_where(
        &self,
        actor: Uuid,
        state: ListState,
        tag: Option<Uuid>,
    ) -> Result<Vec<Item>, AppError> {
        let (required, filter) = state_filter(state);
        let ids = self
            .access
            .permissions()
            .list_accessible(&self.pool, actor, required)
            .await
            .map_err(internal)?;
        let rows = sqlx::query_as::<_, ItemRow>(sqlx::AssertSqlSafe(format!(
            "SELECT {COLUMNS} FROM items WHERE id = ANY($1) AND {filter}
               AND ($3::uuid IS NULL
                    OR id IN (SELECT item_id FROM item_tags WHERE tag_id = $3))
             ORDER BY created_at DESC, id DESC LIMIT $2"
        )))
        .bind(&ids)
        .bind(LIST_LIMIT)
        .bind(tag)
        .fetch_all(&self.pool)
        .await
        .map_err(internal)?;
        Ok(rows.into_iter().map(Item::from).collect())
    }

    /// Changes title and/or description (EDIT). Items in the trash must be restored first.
    ///
    /// # Errors
    /// [`AppError::NotFound`], [`AppError::Forbidden`], [`AppError::Conflict`] for an item in
    /// the trash, or [`AppError::Internal`].
    pub async fn update(
        &self,
        actor: Uuid,
        id: Uuid,
        changes: ItemChanges,
    ) -> Result<Item, AppError> {
        self.require(actor, id, Perms::EDIT).await?;
        let (set_description, description) = match changes.description {
            Some(d) => (true, d),
            None => (false, None),
        };
        let now = self.clock.now();
        let mut tx = self.pool.begin().await.map_err(internal)?;
        self.touched(&mut tx, id, TouchAction::Edited)
            .await
            .map_err(internal)?;
        let row = sqlx::query_as::<_, ItemRow>(sqlx::AssertSqlSafe(format!(
            "UPDATE items SET title = COALESCE($2, title),
                              description = CASE WHEN $3 THEN $4 ELSE description END,
                              updated_at = $5
             WHERE id = $1 AND deleted_at IS NULL
             RETURNING {COLUMNS}"
        )))
        .bind(id)
        .bind(&changes.title)
        .bind(set_description)
        .bind(&description)
        .bind(now)
        .fetch_optional(&mut *tx)
        .await
        .map_err(internal)?;
        // Nothing changed for an item in the trash: dropping `tx` undoes the touch.
        if row.is_some() {
            tx.commit().await.map_err(internal)?;
        } else {
            tx.rollback().await.map_err(internal)?;
        }
        self.or_conflict(id, row).await
    }

    /// Archives (`true`) or unarchives (`false`) an item (MANAGE). Archiving is a reversible
    /// state of its own, separate from the trash (N4).
    ///
    /// # Errors
    /// As [`Self::update`].
    pub async fn set_archived(
        &self,
        actor: Uuid,
        id: Uuid,
        archived: bool,
    ) -> Result<Item, AppError> {
        self.require(actor, id, Perms::MANAGE).await?;
        let now = self.clock.now();
        let mut tx = self.pool.begin().await.map_err(internal)?;
        let was_archived: Option<bool> = sqlx::query_scalar(
            "SELECT archived_at IS NOT NULL FROM items WHERE id = $1 FOR UPDATE",
        )
        .bind(id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(internal)?;
        // Only a real unarchive is a touch; repeating it changes nothing.
        if !archived && was_archived == Some(true) {
            touch::apply(&mut tx, id, TouchAction::Unarchived, now)
                .await
                .map_err(internal)?;
        }
        if was_archived.is_some_and(|was| was != archived) {
            self.announce(&mut tx, id).await.map_err(internal)?;
        }
        let row = sqlx::query_as::<_, ItemRow>(sqlx::AssertSqlSafe(format!(
            "UPDATE items SET archived_at = CASE WHEN $2 THEN COALESCE(archived_at, $3) END,
                              updated_at = $3
             WHERE id = $1 AND deleted_at IS NULL
             RETURNING {COLUMNS}"
        )))
        .bind(id)
        .bind(archived)
        .bind(now)
        .fetch_optional(&mut *tx)
        .await
        .map_err(internal)?;
        if row.is_some() {
            tx.commit().await.map_err(internal)?;
        } else {
            tx.rollback().await.map_err(internal)?;
        }
        self.or_conflict(id, row).await
    }

    /// Moves an item to the trash (`true`) or restores it (`false`). Only the owner may (DELETE,
    /// V6). Trashing twice keeps the first time, so the 30 days do not restart.
    ///
    /// # Errors
    /// [`AppError::NotFound`], [`AppError::Forbidden`] or [`AppError::Internal`].
    pub async fn set_trashed(
        &self,
        actor: Uuid,
        id: Uuid,
        trashed: bool,
    ) -> Result<Item, AppError> {
        self.require(actor, id, Perms::DELETE).await?;
        if trashed && self.protected.is_protected(id).await? {
            return Err(AppError::Conflict(
                "the default notebook cannot be deleted".into(),
            ));
        }
        let now = self.clock.now();
        let mut tx = self.pool.begin().await.map_err(internal)?;
        let was_trashed: Option<bool> =
            sqlx::query_scalar("SELECT deleted_at IS NOT NULL FROM items WHERE id = $1 FOR UPDATE")
                .bind(id)
                .fetch_optional(&mut *tx)
                .await
                .map_err(internal)?;
        // Only a real restore is a touch; repeating it changes nothing.
        if !trashed && was_trashed == Some(true) {
            touch::apply(&mut tx, id, TouchAction::Restored, now)
                .await
                .map_err(internal)?;
        }
        if was_trashed.is_some_and(|was| was != trashed) {
            self.announce(&mut tx, id).await.map_err(internal)?;
        }
        let row = sqlx::query_as::<_, ItemRow>(sqlx::AssertSqlSafe(format!(
            "UPDATE items SET deleted_at = CASE WHEN $2 THEN COALESCE(deleted_at, $3) END,
                              updated_at = $3
             WHERE id = $1
             RETURNING {COLUMNS}"
        )))
        .bind(id)
        .bind(trashed)
        .bind(now)
        .fetch_optional(&mut *tx)
        .await
        .map_err(internal)?;
        tx.commit().await.map_err(internal)?;
        row.map(Item::from).ok_or(AppError::NotFound)
    }

    /// Permanently deletes one item from the trash before its 30 days are over (N4), with its
    /// access relations and invitations. Only the owner may (DELETE, V6), and only an item already
    /// in the trash: deletion always goes through the trash first.
    ///
    /// # Errors
    /// [`AppError::NotFound`], [`AppError::Forbidden`], [`AppError::Conflict`] when it is not in
    /// the trash, or [`AppError::Internal`].
    pub async fn purge(&self, actor: Uuid, id: Uuid) -> Result<(), AppError> {
        self.require(actor, id, Perms::DELETE).await?;
        let mut tx = self.pool.begin().await.map_err(internal)?;
        let trashed: Option<bool> =
            sqlx::query_scalar("SELECT deleted_at IS NOT NULL FROM items WHERE id = $1 FOR UPDATE")
                .bind(id)
                .fetch_optional(&mut *tx)
                .await
                .map_err(internal)?;
        match trashed {
            None => return Err(AppError::NotFound),
            Some(false) => {
                return Err(AppError::Conflict(
                    "only an item in the trash can be deleted permanently".into(),
                ));
            }
            Some(true) => {}
        }
        // Its other devices drop it; the owner is the only one who sees the trash.
        self.announce(&mut tx, id).await.map_err(internal)?;
        sqlx::query("DELETE FROM items WHERE id = $1")
            .bind(id)
            .execute(&mut *tx)
            .await
            .map_err(internal)?;
        self.access
            .remove_item(&mut tx, id)
            .await
            .map_err(internal)?;
        sqlx::query("DELETE FROM invitations WHERE kind = 'item_member' AND object_id = $1")
            .bind(id)
            .execute(&mut *tx)
            .await
            .map_err(internal)?;
        tx.commit().await.map_err(internal)
    }

    /// Permanently deletes items whose trash time ran out before `now` (N4), with their access
    /// relations. Returns how many were purged.
    ///
    /// # Errors
    /// Database errors.
    pub async fn purge_expired(&self, now: DateTime<Utc>) -> sqlx::Result<usize> {
        let cutoff = now - TRASH_RETENTION;
        let mut purged = 0;
        loop {
            let ids: Vec<Uuid> = sqlx::query_scalar(
                "SELECT id FROM items WHERE deleted_at < $1 ORDER BY deleted_at LIMIT $2",
            )
            .bind(cutoff)
            .bind(PURGE_BATCH)
            .fetch_all(&self.pool)
            .await?;
            if ids.is_empty() {
                return Ok(purged);
            }
            for id in ids {
                let mut tx = self.pool.begin().await?;
                // Re-checked inside the transaction: a restore in the meantime wins.
                let deleted = sqlx::query("DELETE FROM items WHERE id = $1 AND deleted_at < $2")
                    .bind(id)
                    .bind(cutoff)
                    .execute(&mut *tx)
                    .await?
                    .rows_affected();
                if deleted == 1 {
                    self.access.remove_item(&mut tx, id).await?;
                    sqlx::query(
                        "DELETE FROM invitations WHERE kind = 'item_member' AND object_id = $1",
                    )
                    .bind(id)
                    .execute(&mut *tx)
                    .await?;
                    purged += 1;
                }
                tx.commit().await?;
            }
        }
    }

    pub(crate) async fn require(
        &self,
        actor: Uuid,
        id: Uuid,
        perms: Perms,
    ) -> Result<(), AppError> {
        self.access
            .permissions()
            .require(&self.pool, actor, id, perms)
            .await
    }

    pub(crate) async fn load(&self, id: Uuid) -> Result<Option<Item>, AppError> {
        let row = sqlx::query_as::<_, ItemRow>(sqlx::AssertSqlSafe(format!(
            "SELECT {COLUMNS} FROM items WHERE id = $1"
        )))
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(internal)?;
        Ok(row.map(Item::from))
    }

    /// `None` from a guarded UPDATE: the item is gone or in the trash.
    async fn or_conflict(&self, id: Uuid, row: Option<ItemRow>) -> Result<Item, AppError> {
        match row {
            Some(row) => Ok(row.into()),
            None if self.load(id).await?.is_some() => Err(AppError::Conflict(
                "the item is in the trash; restore it first".into(),
            )),
            None => Err(AppError::NotFound),
        }
    }

    /// Sets an item's kind-specific status, which the filter engine matches (F1, T3.0.3). Only
    /// the module that owns the kind calls it, inside the transaction of the change, so no other
    /// module writes the `items` table (ADR-0007). It does not touch the item: the change that
    /// caused it already does.
    ///
    /// # Errors
    /// Database errors.
    pub async fn set_status(
        &self,
        conn: &mut PgConnection,
        item: Uuid,
        status: Option<&str>,
    ) -> sqlx::Result<()> {
        sqlx::query("UPDATE items SET status = $2 WHERE id = $1 AND status IS DISTINCT FROM $2")
            .bind(item)
            .bind(status)
            .execute(conn)
            .await?;
        Ok(())
    }
}
