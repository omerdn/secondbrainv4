//! Default notebooks cannot be deleted or handed over (Y7).

use items::{ProtectedItems, SharingFuture};
use kernel::AppError;
use sqlx::PgPool;
use uuid::Uuid;

/// Tells the items module which items are default notebooks.
#[derive(Clone)]
pub struct DefaultNotebooks {
    pool: PgPool,
}

impl DefaultNotebooks {
    #[must_use]
    pub const fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

impl ProtectedItems for DefaultNotebooks {
    fn is_protected(&self, item: Uuid) -> SharingFuture<'_> {
        Box::pin(async move {
            let default: Option<bool> = sqlx::query_scalar(
                "SELECT default_for IS NOT NULL FROM notebooks WHERE item_id = $1",
            )
            .bind(item)
            .fetch_optional(&self.pool)
            .await
            .map_err(|err| AppError::Internal(Box::new(err)))?;
            Ok(default == Some(true))
        })
    }
}
