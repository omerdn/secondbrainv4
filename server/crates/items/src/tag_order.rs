//! The order of the tag strip (PRD E5a, T7.6.11).
//!
//! - Each person picks "recently used first" (the default) or "my own order".
//! - A tag counts as used when the person attaches it to an item or picks it in the strip or in
//!   search. The client reports a pick with an idempotent call.
//! - In "my own order", a tag the person has not placed yet (a new one) comes last.
//! - Both facts are per person: a team tag's use or place changes nothing for teammates. Only
//!   tags the person can see are ever read or written (E2, E3).

use chrono::{DateTime, Utc};
use kernel::{AppError, FieldError, FieldErrorCode, ValidationErrors};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use crate::service::ItemsService;
use crate::tags::{TAG_LIST_LIMIT, Tag, visible_tag_sql};

/// How the strip orders tags.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum TagOrderMode {
    /// Most recently used first; never used ones after them, by name.
    #[default]
    Recent,
    /// The person's own order; tags not placed yet come last, oldest first.
    Custom,
}

impl TagOrderMode {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Recent => "recent",
            Self::Custom => "custom",
        }
    }

    fn parse(raw: &str) -> Self {
        if raw == "custom" {
            Self::Custom
        } else {
            Self::Recent
        }
    }

    /// The `ORDER BY` of the tag list; `u` is the caller's `tag_usage` row, `t` the tag.
    const fn order_sql(self) -> &'static str {
        match self {
            Self::Recent => "u.last_used_at DESC NULLS LAST, lower(t.name), t.id",
            Self::Custom => "u.position ASC NULLS LAST, t.created_at, t.id",
        }
    }
}

/// `GET /tags/order` and the answer of `PUT /tags/order`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct TagOrder {
    pub mode: TagOrderMode,
}

/// `PUT /tags/order` body: the mode, and optionally the person's own order of tag ids.
#[derive(Debug, Clone, Deserialize, TS)]
#[ts(export)]
pub struct SetTagOrderRequest {
    pub mode: TagOrderMode,
    /// The whole own order, first to last. Ids the caller cannot see are ignored; visible tags
    /// left out go back to "not placed" (last).
    #[ts(optional)]
    pub tag_ids: Option<Vec<Uuid>>,
}

impl SetTagOrderRequest {
    /// Checks the list: at most [`TAG_LIST_LIMIT`] ids, none twice.
    ///
    /// # Errors
    /// [`AppError::Validation`] for a list that is too long or repeats an id.
    pub fn validate(&self) -> Result<(), AppError> {
        let Some(ids) = &self.tag_ids else {
            return Ok(());
        };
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
    /// The strip order `actor` chose; "recent" until they choose.
    ///
    /// # Errors
    /// [`AppError::Internal`] on database errors.
    pub async fn tag_order(&self, actor: Uuid) -> Result<TagOrder, AppError> {
        let mode: Option<String> =
            sqlx::query_scalar("SELECT mode FROM tag_order_prefs WHERE user_id = $1")
                .bind(actor)
                .fetch_optional(&self.pool)
                .await
                .map_err(internal)?;
        Ok(TagOrder {
            mode: mode.as_deref().map(TagOrderMode::parse).unwrap_or_default(),
        })
    }

    /// Saves `actor`'s strip order and, when given, their own order of tags. Setting the same
    /// order twice changes nothing.
    ///
    /// # Errors
    /// [`AppError::Validation`] as [`SetTagOrderRequest::validate`], or [`AppError::Internal`].
    pub async fn set_tag_order(
        &self,
        actor: Uuid,
        request: SetTagOrderRequest,
    ) -> Result<TagOrder, AppError> {
        request.validate()?;
        let now = self.clock.now();
        let mut tx = self.pool.begin().await.map_err(internal)?;
        sqlx::query(
            "INSERT INTO tag_order_prefs (user_id, mode, updated_at) VALUES ($1, $2, $3)
             ON CONFLICT (user_id) DO UPDATE SET mode = EXCLUDED.mode, updated_at = EXCLUDED.updated_at",
        )
        .bind(actor)
        .bind(request.mode.as_str())
        .bind(now)
        .execute(&mut *tx)
        .await
        .map_err(internal)?;
        if let Some(ids) = request.tag_ids {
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
        tx.commit().await.map_err(internal)?;
        Ok(TagOrder { mode: request.mode })
    }

    /// Records that `actor` used a tag they can see (E5a). Repeating it is harmless.
    ///
    /// # Errors
    /// [`AppError::NotFound`] for a tag they cannot see (E2, E3), or [`AppError::Internal`].
    pub async fn mark_tag_used(&self, actor: Uuid, tag_id: Uuid) -> Result<(), AppError> {
        let teams = self.tag_teams(actor).await?;
        let visible = visible_tag_sql("$1", "$4");
        let touched = sqlx::query(sqlx::AssertSqlSafe(format!(
            "INSERT INTO tag_usage (user_id, tag_id, last_used_at)
             SELECT $1, t.id, $3 FROM tags t WHERE t.id = $2 AND {visible}
             ON CONFLICT (user_id, tag_id) DO UPDATE
             SET last_used_at = GREATEST(tag_usage.last_used_at, EXCLUDED.last_used_at)"
        )))
        .bind(actor)
        .bind(tag_id)
        .bind(self.clock.now())
        .bind(&teams)
        .execute(&self.pool)
        .await
        .map_err(internal)?
        .rows_affected();
        if touched == 0 {
            return Err(AppError::NotFound);
        }
        Ok(())
    }

    /// The tags `actor` can see, in the order they chose (E4, E5a).
    pub(crate) async fn ordered_tags(&self, actor: Uuid) -> Result<Vec<Tag>, AppError> {
        let mode = self.tag_order(actor).await?.mode;
        let teams = self.tag_teams(actor).await?;
        let visible = visible_tag_sql("$1", "$3");
        let order = mode.order_sql();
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

    /// When `actor` last used each tag, for tests and the strip's own bookkeeping.
    ///
    /// # Errors
    /// [`AppError::Internal`] on database errors.
    pub async fn tag_last_used(
        &self,
        actor: Uuid,
        tag_id: Uuid,
    ) -> Result<Option<DateTime<Utc>>, AppError> {
        sqlx::query_scalar("SELECT last_used_at FROM tag_usage WHERE user_id = $1 AND tag_id = $2")
            .bind(actor)
            .bind(tag_id)
            .fetch_optional(&self.pool)
            .await
            .map_err(internal)
            .map(Option::flatten)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modes_round_trip_and_default_to_recent() {
        for mode in [TagOrderMode::Recent, TagOrderMode::Custom] {
            assert_eq!(TagOrderMode::parse(mode.as_str()), mode);
        }
        assert_eq!(TagOrderMode::parse("other"), TagOrderMode::Recent);
        assert_eq!(TagOrderMode::default(), TagOrderMode::Recent);
    }

    #[test]
    fn order_lists_are_bounded_and_distinct() {
        let request = |ids: Option<Vec<Uuid>>| SetTagOrderRequest {
            mode: TagOrderMode::Custom,
            tag_ids: ids,
        };
        assert!(request(None).validate().is_ok());
        let id = Uuid::now_v7();
        assert!(request(Some(vec![id, Uuid::now_v7()])).validate().is_ok());
        assert!(request(Some(vec![id, id])).validate().is_err());
        let too_many = (0..=TAG_LIST_LIMIT).map(|_| Uuid::now_v7()).collect();
        assert!(request(Some(too_many)).validate().is_err());
    }
}
