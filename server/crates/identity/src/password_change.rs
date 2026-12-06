//! Changing the password while signed in (PRD HS6, T7.7.14).
//!
//! The current password must be given. On success every other session of the user ends; the one
//! that made the change stays signed in.

use kernel::{AppError, FieldError, FieldErrorCode, ValidationErrors};
use uuid::Uuid;

use crate::events::SessionsEnded;
use crate::password;
use crate::service::{AuthContext, IdentityService, blocking};

fn wrong_password() -> AppError {
    ValidationErrors::from(FieldError::new(
        "current_password",
        FieldErrorCode::Invalid,
        "the current password is wrong",
    ))
    .into()
}

impl IdentityService {
    /// Sets a new password after checking the current one, and ends the user's other sessions.
    /// An account made through Google or Apple has no password to change.
    ///
    /// # Errors
    /// [`AppError::Validation`] on `current_password` when it is wrong or there is none;
    /// [`AppError::Internal`].
    pub async fn change_password(
        &self,
        auth: AuthContext,
        current: String,
        new: String,
    ) -> Result<(), AppError> {
        let stored: Option<Option<String>> = sqlx::query_scalar(
            "SELECT password_hash FROM auth_identities
             WHERE user_id = $1 AND provider = 'password'",
        )
        .bind(auth.user_id.as_uuid())
        .fetch_optional(self.pool())
        .await
        .map_err(AppError::internal)?;
        let stored = stored.flatten();
        let matches = blocking(move || match stored {
            Some(hash) => password::verify(&current, &hash),
            None => {
                password::verify_dummy(&current);
                false
            }
        })
        .await?;
        if !matches {
            return Err(wrong_password());
        }
        let hash = blocking(move || password::hash(&new))
            .await?
            .map_err(AppError::internal)?;

        let mut tx = self.pool().begin().await.map_err(AppError::internal)?;
        sqlx::query(
            "UPDATE auth_identities SET password_hash = $2
             WHERE user_id = $1 AND provider = 'password'",
        )
        .bind(auth.user_id.as_uuid())
        .bind(&hash)
        .execute(&mut *tx)
        .await
        .map_err(AppError::internal)?;
        let ended: Vec<Uuid> =
            sqlx::query_scalar("DELETE FROM sessions WHERE user_id = $1 AND id <> $2 RETURNING id")
                .bind(auth.user_id.as_uuid())
                .bind(auth.session_id.as_uuid())
                .fetch_all(&mut *tx)
                .await
                .map_err(AppError::internal)?;
        for id in ended {
            db::outbox::publish(
                &mut tx,
                &SessionsEnded {
                    user_id: auth.user_id,
                    session_id: Some(crate::model::SessionId::from_uuid(id)),
                },
            )
            .await
            .map_err(AppError::internal)?;
        }
        tx.commit().await.map_err(AppError::internal)?;
        tracing::info!("password changed");
        Ok(())
    }
}
