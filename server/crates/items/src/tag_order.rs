//! The order of the tag strip (PRD E5a, T7.6.11, T7.6.17, T7.6.18).
//!
//! - The strip follows the person's own order; there is no other ordering (owner decision
//!   2026-12-05). A tag the person has not placed yet (a new one) comes last, oldest first.
//! - The order is per person: a team tag's place changes nothing for teammates. Only tags the
//!   person can see are ever read or written (E2, E3).

use kernel::{AppError, FieldError, FieldErrorCode, ValidationErrors};
use serde::Deserialize;
use ts_rs::TS;
use uuid::Uuid;

use crate::service::ItemsService;
use crate::tags::{TAG_LIST_LIMIT, Tag, visible_tag_sql};

/// The `ORDER BY` of the tag list; `u` is the caller's `tag_usage` row, `t` the tag.
const OWN_ORDER_SQL: &str = "u.position ASC NULLS LAST, t.created_at, t.id";

/// `PUT /tags/order` body: the person's own order of tag ids.
#[derive(Debug, Clone, Deserialize, TS)]
#[ts(export)]
pub struct SetTagOrderRequest {
    /// The whole own order, first to last. Ids the caller cannot see are ignored; visible tags
    /// left out go back to "not placed" (last).
    pub tag_ids: Vec<Uuid>,
}

impl SetTagOrderRequest {
    /// Checks the list: at most [`TAG_LIST_LIMIT`] ids, none twice.
    ///
    /// # Errors
    /// [`AppError::Validation`] for a list that is too long or repeats an id.
    pub fn validate(&self) -> Result<(), AppError> {
        let ids = &self.tag_ids;
        let too_long = i64::try_from(ids.len()).map_or(true, |n| n > TAG_LIST_LIMIT);
        let mut seen = std::collections::HashSet::new();
        let repeats = !ids.iter().all(|id| seen.insert(*id));
        if too_long || repeats {
            return Err(ValidationErrors::from(FieldError::new(
                "tag_ids",
                FieldErrorCode::Invalid,
                "at most 500 distinct tag ids",
            ))
            .into());
        }
        Ok(())
    }
}

fn internal(err: impl std::error::Error + Send + Sync + 'static) -> AppError {
    AppError::Internal(Box::new(err))
}

impl ItemsService {
    /// Saves `actor`'s own order of tags. Setting the same order twice changes nothing.
    ///
    /// # Errors
    /// [`AppError::Validation`] as [`SetTagOrderRequest::validate`], or [`AppError::Internal`].
    pub async fn set_tag_order(
        &self,
        actor: Uuid,
        request: SetTagOrderRequest,
    ) -> Result<(), AppError> {
        request.validate()?;
        let ids = request.tag_ids;
        let mut tx = self.pool.begin().await.map_err(internal)?;
        {
            let teams = self.tag_teams(actor).await?;
            sqlx::query("UPDATE tag_usage SET position = NULL WHERE user_id = $1")
                .bind(actor)
                .execute(&mut *tx)
                .await
                .map_err(internal)?;
            let visible = visible_tag_sql("$1", "$3");
            sqlx::query(sqlx::AssertSqlSafe(format!(
                "INSERT INTO tag_usage (user_id, tag_id, position)
                 SELECT $1, t.id, (o.ord - 1)::integer
                 FROM unnest($2::uuid[]) WITH ORDINALITY AS o(id, ord)
                 JOIN tags t ON t.id = o.id
                 WHERE {visible}
                 ON CONFLICT (user_id, tag_id) DO UPDATE SET position = EXCLUDED.position"
            )))
            .bind(actor)
            .bind(&ids)
            .bind(&teams)
            .execute(&mut *tx)
            .await
            .map_err(internal)?;
        }
        tx.commit().await.map_err(internal)
    }

    /// The tags `actor` can see, in their own order (E4, E5a).
    pub(crate) async fn ordered_tags(&self, actor: Uuid) -> Result<Vec<Tag>, AppError> {
        let teams = self.tag_teams(actor).await?;
        let visible = visible_tag_sql("$1", "$3");
        let order = OWN_ORDER_SQL;
        sqlx::query_as::<_, Tag>(sqlx::AssertSqlSafe(format!(
            "SELECT t.id, t.owner_team_id AS team_id, t.name, t.color, t.created_at, t.updated_at
             FROM tags t
             LEFT JOIN tag_usage u ON u.tag_id = t.id AND u.user_id = $1
             WHERE {visible}
             ORDER BY {order} LIMIT $2"
        )))
        .bind(actor)
        .bind(TAG_LIST_LIMIT)
        .bind(&teams)
        .fetch_all(&self.pool)
        .await
        .map_err(internal)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn order_lists_are_bounded_and_distinct() {
        let request = |tag_ids: Vec<Uuid>| SetTagOrderRequest { tag_ids };
        assert!(request(Vec::new()).validate().is_ok());
        let id = Uuid::now_v7();
        assert!(request(vec![id, Uuid::now_v7()]).validate().is_ok());
        assert!(request(vec![id, id]).validate().is_err());
        let too_many = (0..=TAG_LIST_LIMIT).map(|_| Uuid::now_v7()).collect();
        assert!(request(too_many).validate().is_err());
    }
}
