//! Items whose members stay the same (PRD R14, T7.7.29): a routine linked to trackers. Someone
//! who joins or leaves one joins or leaves the others, in the same transaction.

use access::{Relation, RelationTuple};
use serde::Serialize;
use sqlx::PgConnection;
use ts_rs::TS;
use uuid::Uuid;

use crate::service::ItemsService;

/// The relations that follow a person across synced items: their membership, never ownership.
const SYNCED_RELATIONS: [Relation; 4] = [
    Relation::Assignee,
    Relation::Watcher,
    Relation::Editor,
    Relation::Viewer,
];

/// An item whose members follow this one (R14), as `GET /items/{id}/members` lists it, so the
/// person adding or removing someone is told first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct SyncedItem {
    pub id: Uuid,
    pub kind: String,
    pub title: String,
}

/// The items linked to `item` by member-synced links, directly or through each other, without
/// `item` itself. Items in the trash are left out.
///
/// # Errors
/// Database errors.
pub(crate) async fn synced_items(conn: &mut PgConnection, item: Uuid) -> sqlx::Result<Vec<Uuid>> {
    sqlx::query_scalar(
        "WITH RECURSIVE synced (id) AS (
             SELECT $1::uuid
             UNION
             SELECT CASE WHEN l.source_item_id = s.id THEN l.target_item_id
                         ELSE l.source_item_id END
             FROM synced s
             JOIN item_links l ON l.source_item_id = s.id OR l.target_item_id = s.id
             JOIN items src ON src.id = l.source_item_id AND src.kind = 'routine'
             JOIN items dst ON dst.id = l.target_item_id AND dst.kind = 'tracker'
         )
         SELECT synced.id FROM synced JOIN items ON items.id = synced.id
         WHERE synced.id <> $1 AND items.deleted_at IS NULL
         ORDER BY synced.id",
    )
    .bind(item)
    .fetch_all(conn)
    .await
}

impl ItemsService {
    /// Whether two items have the same members with the same roles, owners aside (R14).
    ///
    /// # Errors
    /// [`kernel::AppError::Internal`].
    pub async fn same_members(&self, a: Uuid, b: Uuid) -> Result<bool, kernel::AppError> {
        let members = |item: Uuid| async move {
            let mut pairs: Vec<(Uuid, &'static str)> = self
                .access
                .item_members(&self.pool, item)
                .await
                .map_err(|err| kernel::AppError::Internal(Box::new(err)))?
                .into_iter()
                .filter(|tuple| SYNCED_RELATIONS.contains(&tuple.relation()))
                .map(|tuple| (tuple.subject_id(), tuple.relation().as_str()))
                .collect();
            pairs.sort_unstable();
            pairs.dedup();
            Ok::<_, kernel::AppError>(pairs)
        };
        Ok(members(a).await? == members(b).await?)
    }

    /// Gives `user` the `relation` on every item synced with `item` (R14).
    pub(crate) async fn grant_on_synced(
        &self,
        conn: &mut PgConnection,
        item: Uuid,
        relation: Relation,
        user: Uuid,
    ) -> sqlx::Result<()> {
        for other in synced_items(&mut *conn, item).await? {
            self.access
                .grant(&mut *conn, RelationTuple::new(other, relation, user))
                .await?;
        }
        Ok(())
    }

    /// Ends `user`'s membership on every item synced with `item` (R14). Ownership stays.
    pub(crate) async fn revoke_on_synced(
        &self,
        conn: &mut PgConnection,
        item: Uuid,
        user: Uuid,
    ) -> sqlx::Result<()> {
        for other in synced_items(&mut *conn, item).await? {
            for tuple in self.access.item_members(&mut *conn, other).await? {
                if tuple.subject_id() == user && SYNCED_RELATIONS.contains(&tuple.relation()) {
                    self.access.revoke(&mut *conn, tuple).await?;
                }
            }
        }
        Ok(())
    }

    /// The items synced with `item` that `actor` can view (R14).
    pub(crate) async fn visible_synced(
        &self,
        actor: Uuid,
        item: Uuid,
    ) -> sqlx::Result<Vec<SyncedItem>> {
        let mut conn = self.pool.acquire().await?;
        let ids = synced_items(&mut conn, item).await?;
        let mut visible = Vec::new();
        for id in ids {
            if self
                .access
                .permissions()
                .check(&mut *conn, actor, id, access::Perms::VIEW)
                .await?
            {
                let (kind, title): (String, String) =
                    sqlx::query_as("SELECT kind, title FROM items WHERE id = $1")
                        .bind(id)
                        .fetch_one(&mut *conn)
                        .await?;
                visible.push(SyncedItem { id, kind, title });
            }
        }
        Ok(visible)
    }
}
