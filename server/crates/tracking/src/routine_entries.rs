//! Entries written for routine completions (PRD R14, T7.7.29). `routines` publishes the
//! completion and its undoing through the outbox; this module writes and removes the entries of
//! the linked trackers. Both handlers can run more than once and in either order.

use access::Perms;
use kernel::AppError;
use uuid::Uuid;

use crate::events::{RoutineCompletionLogged, RoutineCompletionUndone};
use crate::model::{NewEntry, OwnerKind};
use crate::repo;
use crate::service::TrackerEntries;

fn internal(err: impl std::error::Error + Send + Sync + 'static) -> AppError {
    AppError::Internal(Box::new(err))
}

impl TrackerEntries {
    /// Writes the entries of a routine completion, each carrying the completion's id (R14).
    /// A tracker the person can no longer edit, or which is in the trash, is skipped; so is
    /// everything once the completion was taken back. Returns how many entries were written.
    ///
    /// # Errors
    /// [`AppError::Internal`].
    pub async fn log_routine_completion(
        &self,
        event: &RoutineCompletionLogged,
    ) -> Result<usize, AppError> {
        let now = self.clock.now();
        let mut written = 0;
        let mut tx = self.pool.begin().await.map_err(internal)?;
        // Undone before this delivery (no ordering between the two events): nothing to write.
        if !repo::entry_is_live(&mut *tx, event.completion_id)
            .await
            .map_err(internal)?
        {
            return Ok(0);
        }
        for value in &event.values {
            if !self.may_log(event.user_id, value.tracker_id).await? {
                continue;
            }
            let entry = NewEntry {
                tracker_item_id: value.tracker_id,
                user_id: event.user_id,
                value: value.value,
                occurred_at: event.occurred_at,
                local_date: event.local_date,
                note_block_id: None,
                note: None,
            };
            let stored = repo::insert_sourced_entry(&mut *tx, &entry, event.completion_id, now)
                .await
                .map_err(internal)?;
            if stored.is_some() {
                self.items
                    .record_entry(&mut tx, event.user_id, value.tracker_id)
                    .await
                    .map_err(internal)?;
                written += 1;
            }
        }
        tx.commit().await.map_err(internal)?;
        Ok(written)
    }

    /// Deletes the entries written for a completion that was taken back (R14). Returns how many.
    ///
    /// # Errors
    /// [`AppError::Internal`].
    pub async fn undo_routine_completion(
        &self,
        event: &RoutineCompletionUndone,
    ) -> Result<u64, AppError> {
        repo::soft_delete_sourced_entries(&self.pool, event.completion_id, self.clock.now())
            .await
            .map_err(internal)
    }

    /// Whether `user` may still add to `tracker`: EDIT, a standalone tracker not in the trash.
    async fn may_log(&self, user: Uuid, tracker: Uuid) -> Result<bool, AppError> {
        if !self
            .permissions
            .check(&self.pool, user, tracker, Perms::EDIT)
            .await
            .map_err(internal)?
        {
            return Ok(false);
        }
        let item = match self.items.get(user, tracker).await {
            Ok(item) => item,
            Err(AppError::NotFound) => return Ok(false),
            Err(err) => return Err(err),
        };
        let definition = repo::get_tracker(&self.pool, tracker)
            .await
            .map_err(internal)?;
        Ok(item.deleted_at.is_none()
            && definition.is_some_and(|d| d.owner_kind == OwnerKind::Standalone))
    }
}

/// Subscribes the tracker side of routine completions (call from `app::run`).
pub fn register(dispatcher: &mut db::outbox::Dispatcher, entries: TrackerEntries) {
    {
        let entries = entries.clone();
        dispatcher.subscribe(
            "tracking.routine-completion-entries",
            move |event: RoutineCompletionLogged, _| {
                let entries = entries.clone();
                async move {
                    entries
                        .log_routine_completion(&event)
                        .await
                        .map(|_| ())
                        .map_err(|err| Box::new(err) as db::outbox::HandlerError)
                }
            },
        );
    }
    dispatcher.subscribe(
        "tracking.routine-completion-undone",
        move |event: RoutineCompletionUndone, _| {
            let entries = entries.clone();
            async move {
                entries
                    .undo_routine_completion(&event)
                    .await
                    .map(|_| ())
                    .map_err(|err| Box::new(err) as db::outbox::HandlerError)
            }
        },
    );
}
