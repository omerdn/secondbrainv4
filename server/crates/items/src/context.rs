//! What `access` needs to know about items (ADR-0007: through an interface, not SQL from
//! `access`).

use std::collections::HashMap;

use access::{AccessContext, ItemAttrs, RolePolicy, TeamVisibility};
use sqlx::PgConnection;
use uuid::Uuid;

/// Whether the item `i` belongs to an add-on module that is off for its owner (M1): its kind is
/// `module:<key>` or `module:<key>-<name>` and `enabled_modules` has no row for the key and owner.
pub(crate) const SWITCHED_OFF: &str = "(i.kind LIKE 'module:%' AND NOT EXISTS (
        SELECT 1 FROM enabled_modules m
        WHERE m.module_key = split_part(substr(i.kind, 8), '-', 1)
          AND (m.user_id = i.owner_user_id OR m.team_id = i.owner_team_id)))";

/// Item attributes for `compute_access` (team visibility mode, creator, a switched-off module; a team page has no
/// creator here, see below). Team role matrices are
/// the defaults until the `teams` module provides them (T5.1.2).
#[derive(Debug, Clone, Copy, Default)]
pub struct ItemsAccessContext;

impl AccessContext for ItemsAccessContext {
    async fn item_attrs(
        &self,
        conn: &mut PgConnection,
        items: &[Uuid],
    ) -> sqlx::Result<HashMap<Uuid, ItemAttrs>> {
        let rows = sqlx::query_as::<_, (Uuid, Option<String>, Uuid, bool, bool)>(
            sqlx::AssertSqlSafe(format!(
                "SELECT i.id, i.team_visibility, i.created_by,
                    i.kind = 'page' AND i.owner_team_id IS NOT NULL,
                    {SWITCHED_OFF}
             FROM items i WHERE i.id = ANY($1)"
            )),
        )
        .bind(items)
        .fetch_all(conn)
        .await?;
        Ok(rows
            .into_iter()
            .map(|(id, mode, created_by, team_page, switched_off)| {
                let team_visibility = match mode.as_deref() {
                    Some("assignees") => TeamVisibility::Assignees,
                    _ => TeamVisibility::All,
                };
                (
                    id,
                    ItemAttrs {
                        team_visibility,
                        // A team page is seen through its notebook (Y2); on the page itself only
                        // managers and above hold their role (T5.1.5), not whoever wrote it, so
                        // leaving the notebook's chosen people takes its pages away too.
                        created_by: (!team_page).then_some(created_by),
                        switched_off,
                    },
                )
            })
            .collect())
    }

    async fn team_policies(
        &self,
        _conn: &mut PgConnection,
        _teams: &[Uuid],
    ) -> sqlx::Result<HashMap<Uuid, RolePolicy>> {
        Ok(HashMap::new())
    }
}
