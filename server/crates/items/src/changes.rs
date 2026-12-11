//! "Something changed" events for shared objects (T7.7.50, ARCHITECTURE §2, §10.1).
//!
//! When an item changes, everyone who can view it gets `item.changed {id, kind}` on their own
//! `user:` channel, sent when the change's transaction commits. The event carries ids only; the
//! client refetches over HTTP, where the usual checks apply. Changes other members must not be
//! able to notice (a personal tag, a link, an unanswered invitation: V9, E2, G5) send nothing,
//! the same rule as `last_touched_at`.

use identity::UserId;
use realtime::{Channel, Event};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::service::ItemsService;
use crate::touch::TouchAction;

/// The event name the client's invalidation rules know.
pub const CHANGED_EVENT: &str = "item.changed";

/// Whether `action` is announced to the item's viewers.
#[must_use]
pub const fn announces(action: TouchAction) -> bool {
    match action {
        TouchAction::Edited
        | TouchAction::Completed
        | TouchAction::EntryLogged
        | TouchAction::MemberJoined
        | TouchAction::Unarchived
        | TouchAction::Restored
        | TouchAction::Archived
        | TouchAction::Trashed => true,
        TouchAction::Viewed
        | TouchAction::Linked
        | TouchAction::Unlinked
        | TouchAction::Tagged
        | TouchAction::Invited
        | TouchAction::InvitationDeclined => false,
    }
}

impl ItemsService {
    /// Tells everyone who can view `item` that it changed; call it inside the transaction of
    /// the change, so nothing is sent if it rolls back.
    ///
    /// # Errors
    /// Database errors.
    pub(crate) async fn announce(&self, conn: &mut PgConnection, item: Uuid) -> sqlx::Result<()> {
        let kind: Option<String> = sqlx::query_scalar("SELECT kind FROM items WHERE id = $1")
            .bind(item)
            .fetch_optional(&mut *conn)
            .await?;
        let Some(kind) = kind else {
            return Ok(());
        };
        let viewers = self.access.permissions().viewers(&mut *conn, item).await?;
        let event = Event {
            name: CHANGED_EVENT.into(),
            data: serde_json::json!({ "id": item, "kind": kind }),
        };
        for user in viewers {
            self.notifier
                .publish(&mut *conn, &Channel::User(UserId::from_uuid(user)), &event)
                .await
                .map_err(|err| match err {
                    realtime::PublishError::Database(err) => err,
                    other => sqlx::Error::Protocol(other.to_string()),
                })?;
        }
        Ok(())
    }

    /// Applies a touch (H4) and announces the change when other viewers may notice it.
    pub(crate) async fn touched(
        &self,
        conn: &mut PgConnection,
        item: Uuid,
        action: TouchAction,
    ) -> sqlx::Result<()> {
        crate::touch::apply(&mut *conn, item, action, self.clock.now()).await?;
        if announces(action) {
            self.announce(conn, item).await?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_changes_every_viewer_may_notice_are_announced() {
        // The hidden ones are exactly those that do not move `last_touched_at` either, apart
        // from archiving and trashing, which change what every member sees.
        for action in [
            TouchAction::Viewed,
            TouchAction::Linked,
            TouchAction::Unlinked,
            TouchAction::Tagged,
            TouchAction::Invited,
            TouchAction::InvitationDeclined,
        ] {
            assert!(!announces(action), "{action:?}");
            assert!(!action.is_touch(), "{action:?}");
        }
        for action in [TouchAction::Archived, TouchAction::Trashed] {
            assert!(announces(action));
        }
        for action in [
            TouchAction::Edited,
            TouchAction::Completed,
            TouchAction::EntryLogged,
            TouchAction::MemberJoined,
            TouchAction::Unarchived,
            TouchAction::Restored,
        ] {
            assert!(announces(action) && action.is_touch(), "{action:?}");
        }
    }
}
