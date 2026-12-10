//! Routines linked to trackers (PRD R14, T7.7.29) against a real Postgres 17: the link rules,
//! the entries written for each completion through the outbox, and members kept the same.
//! Requires Docker (or `TEST_DATABASE_URL`).

// Integration-test file: panics are the failure mechanism, including in helpers.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use access::{AccessConfig, AccessEngine};
use chrono::{DateTime, NaiveDate, TimeZone, Utc};
use db::testing::TestDb;
use identity::{EmailSettings, IdentityService};
use items::{
    CreateInvitationRequest, InvitationRole, ItemsAccessContext, ItemsService, SharingFuture,
    SharingPolicy,
};
use kernel::email::RecordingEmailSender;
use kernel::{AppError, FixedClock, PageRequest};
use routines::{
    CompleteRoutineRequest, CreateRoutineRequest, RoutinesService, SetRoutineTrackersRequest,
    TrackerAmount, UndoCompletionQuery,
};
use rust_decimal::Decimal;
use tracking::{
    Aggregation, CreateTrackerRequest, Direction, Period, RoutineCompletionLogged,
    RoutineCompletionUndone, TrackerEntries,
};
use uuid::Uuid;

/// Friday 20 November 2026, noon in Istanbul.
fn now() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 11, 20, 9, 0, 0).unwrap()
}

fn day(d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 11, d).unwrap()
}

/// Everyone may share with everyone: friendship is not what these tests are about.
struct Anyone;

impl SharingPolicy for Anyone {
    fn can_share(&self, _from: Uuid, _to: Uuid) -> SharingFuture<'_> {
        Box::pin(async { Ok(true) })
    }
}

struct World {
    db: TestDb,
    items: ItemsService,
    routines: RoutinesService,
    entries: TrackerEntries,
}

impl World {
    async fn new() -> Self {
        let db = TestDb::new().await;
        let clock: kernel::SharedClock = Arc::new(FixedClock::new(now()));
        let access = AccessEngine::new(ItemsAccessContext, AccessConfig::default());
        let items = ItemsService::new(db.pool().clone(), clock.clone(), access.clone())
            .with_sharing(Arc::new(Anyone));
        let identity = IdentityService::new(
            db.pool().clone(),
            clock.clone(),
            EmailSettings {
                sender: Arc::new(RecordingEmailSender::default()),
                web_url: "https://app.test".into(),
            },
        );
        let routines = RoutinesService::new(
            db.pool().clone(),
            clock.clone(),
            access.permissions(),
            items.clone(),
        );
        let entries = TrackerEntries::new(
            db.pool().clone(),
            clock,
            access.permissions(),
            items.clone(),
            identity,
        );
        Self {
            db,
            items,
            routines,
            entries,
        }
    }

    async fn routine(&self, owner: Uuid) -> Uuid {
        self.routines
            .create(
                owner,
                CreateRoutineRequest {
                    team: None,
                    title: "Koşu".into(),
                    description: None,
                    timezone: "Europe/Istanbul".into(),
                    rrule: "FREQ=DAILY".into(),
                    daily_target: Some(1),
                    start_date: Some(day(15)),
                    end_date: None,
                    reminder_times: None,
                    completion_mode: None,
                    rotation: None,
                },
            )
            .await
            .unwrap()
            .item
            .id
    }

    async fn tracker(&self, owner: Uuid, title: &str) -> Uuid {
        self.entries
            .create_tracker(
                owner,
                CreateTrackerRequest {
                    team: None,
                    title: title.into(),
                    description: None,
                    unit: "km".into(),
                    target_value: Decimal::from(20),
                    period: Period::Week,
                    aggregation: Aggregation::Sum,
                    direction: Direction::Increase,
                },
            )
            .await
            .unwrap()
            .item
            .id
    }

    async fn link(&self, owner: Uuid, routine: Uuid, trackers: &[Uuid]) -> Result<(), AppError> {
        self.routines
            .set_trackers(
                owner,
                routine,
                SetRoutineTrackersRequest {
                    tracker_ids: trackers.to_vec(),
                },
            )
            .await
            .map(|_| ())
    }

    /// `who` joins `item` as an assignee through an invitation from `owner`.
    async fn join(&self, owner: Uuid, who: Uuid, item: Uuid) {
        let invitation = self
            .items
            .invite(
                owner,
                item,
                CreateInvitationRequest {
                    to_user: who,
                    role: InvitationRole::Assignee,
                },
            )
            .await
            .unwrap();
        self.items
            .accept_invitation(who, invitation.id)
            .await
            .unwrap();
    }

    async fn complete(
        &self,
        who: Uuid,
        routine: Uuid,
        date: NaiveDate,
        amounts: &[(Uuid, i64)],
    ) -> Result<routines::RoutineDay, AppError> {
        self.routines
            .complete(
                who,
                routine,
                CompleteRoutineRequest {
                    date: Some(date),
                    count: None,
                    entries: Some(
                        amounts
                            .iter()
                            .map(|&(tracker_id, value)| TrackerAmount {
                                tracker_id,
                                value: Decimal::from(value),
                            })
                            .collect(),
                    ),
                },
            )
            .await
    }

    /// Delivers every routine event in the outbox, twice, as a retrying dispatcher could.
    async fn deliver(&self) {
        for _ in 0..2 {
            let rows: Vec<(String, serde_json::Value)> = sqlx::query_as(
                "SELECT event_type, payload FROM outbox
                 WHERE event_type IN ('routine.completion_logged', 'routine.completion_undone')
                 ORDER BY id",
            )
            .fetch_all(self.db.pool())
            .await
            .unwrap();
            for (kind, payload) in rows {
                if kind == "routine.completion_logged" {
                    let event: RoutineCompletionLogged = serde_json::from_value(payload).unwrap();
                    self.entries.log_routine_completion(&event).await.unwrap();
                } else {
                    let event: RoutineCompletionUndone = serde_json::from_value(payload).unwrap();
                    self.entries.undo_routine_completion(&event).await.unwrap();
                }
            }
        }
    }

    /// A tracker's live entries as (user, value, day).
    async fn entries_of(&self, viewer: Uuid, tracker: Uuid) -> Vec<(Uuid, String, NaiveDate)> {
        let page = PageRequest::from_params(kernel::PageParams::default()).unwrap();
        let mut entries: Vec<_> = self
            .entries
            .list(viewer, tracker, (None, None), &page)
            .await
            .unwrap()
            .items
            .into_iter()
            .map(|e| (e.user_id, e.value.to_string(), e.local_date))
            .collect();
        entries.sort();
        entries
    }
}

fn is_invalid(result: Result<(), AppError>) -> bool {
    matches!(result, Err(AppError::Validation(_)))
}

#[tokio::test]
async fn r14_a_routine_links_only_to_its_owners_trackers_with_the_same_members() {
    let w = World::new().await;
    let (ali, ayse) = (Uuid::now_v7(), Uuid::now_v7());
    let routine = w.routine(ali).await;
    let mine = w.tracker(ali, "Mesafe").await;
    let theirs = w.tracker(ayse, "Ayşe'nin mesafesi").await;
    let shared = w.tracker(ali, "Ortak mesafe").await;
    w.join(ali, ayse, shared).await;

    // Someone else's tracker, even one Ali can see: not the same owner.
    w.join(ayse, ali, theirs).await;
    assert!(is_invalid(w.link(ali, routine, &[theirs]).await));
    // A personal routine and a shared tracker: not the same members.
    assert!(is_invalid(w.link(ali, routine, &[shared]).await));
    // Only the routine's owner sets its trackers.
    w.join(ali, ayse, routine).await;
    assert!(matches!(
        w.link(ayse, routine, &[mine]).await,
        Err(AppError::Forbidden)
    ));
    // The generic link endpoint does not bypass R14.
    assert!(matches!(
        w.items.link(ali, routine, mine).await,
        Err(AppError::Validation(_))
    ));

    // Now the routine and the shared tracker have the same members.
    w.link(ali, routine, &[shared]).await.unwrap();
    let linked = w.routines.linked_trackers(ayse, routine).await.unwrap();
    assert_eq!(linked.len(), 1);
    assert_eq!(linked[0].item.id, shared);
    // Unlinking leaves the members alone.
    w.link(ali, routine, &[]).await.unwrap();
    assert!(
        w.routines
            .linked_trackers(ali, routine)
            .await
            .unwrap()
            .is_empty()
    );
}

#[tokio::test]
async fn r14_each_completion_writes_its_amounts_once_and_undo_takes_them_back() {
    let w = World::new().await;
    let ali = Uuid::now_v7();
    let routine = w.routine(ali).await;
    let distance = w.tracker(ali, "Mesafe").await;
    let minutes = w.tracker(ali, "Süre").await;
    w.link(ali, routine, &[distance, minutes]).await.unwrap();

    // Back-dated (R7): the entries are on that day. Only one amount: "Kaydetme" for the other.
    w.complete(ali, routine, day(19), &[(distance, 5)])
        .await
        .unwrap();
    w.complete(ali, routine, day(20), &[(distance, 7), (minutes, 40)])
        .await
        .unwrap();
    // Delivered twice: still one entry each.
    w.deliver().await;
    assert_eq!(
        w.entries_of(ali, distance).await,
        vec![(ali, "5".into(), day(19)), (ali, "7".into(), day(20))]
    );
    assert_eq!(
        w.entries_of(ali, minutes).await,
        vec![(ali, "40".into(), day(20))]
    );
    // The latest value is offered next time.
    let linked = w.routines.linked_trackers(ali, routine).await.unwrap();
    let last = |id: Uuid| linked.iter().find(|t| t.item.id == id).unwrap().last_value;
    assert_eq!(last(distance), Some(Decimal::from(7)));
    assert_eq!(last(minutes), Some(Decimal::from(40)));

    // Undoing the completion deletes its entries, and only them.
    w.routines
        .undo_completion(
            ali,
            routine,
            UndoCompletionQuery {
                date: Some(day(20)),
            },
        )
        .await
        .unwrap();
    w.deliver().await;
    assert_eq!(
        w.entries_of(ali, distance).await,
        vec![(ali, "5".into(), day(19))]
    );
    assert!(w.entries_of(ali, minutes).await.is_empty());

    // Deleting the entry keeps the completion.
    let entry = w
        .entries
        .list(
            ali,
            distance,
            (None, None),
            &PageRequest::from_params(kernel::PageParams::default()).unwrap(),
        )
        .await
        .unwrap()
        .items[0]
        .id;
    w.entries.delete(ali, distance, entry).await.unwrap();
    let days = w
        .routines
        .days(
            ali,
            routine,
            routines::RoutineDaysQuery {
                from: Some(day(19)),
                to: Some(day(19)),
            },
        )
        .await
        .unwrap();
    assert!(days[0].complete);
    // An entry on the tracker does not complete the routine.
    assert!(
        !w.routines
            .days(
                ali,
                routine,
                routines::RoutineDaysQuery {
                    from: Some(day(20)),
                    to: Some(day(20)),
                },
            )
            .await
            .unwrap()[0]
            .complete
    );
}

#[tokio::test]
async fn r14_undo_delivered_first_leaves_no_entry() {
    let w = World::new().await;
    let ali = Uuid::now_v7();
    let routine = w.routine(ali).await;
    let distance = w.tracker(ali, "Mesafe").await;
    w.link(ali, routine, &[distance]).await.unwrap();
    w.complete(ali, routine, day(20), &[(distance, 7)])
        .await
        .unwrap();
    w.routines
        .undo_completion(
            ali,
            routine,
            UndoCompletionQuery {
                date: Some(day(20)),
            },
        )
        .await
        .unwrap();
    // The undo is handled before the completion (no ordering between events).
    let undone: serde_json::Value = sqlx::query_scalar(
        "SELECT payload FROM outbox WHERE event_type = 'routine.completion_undone'",
    )
    .fetch_one(w.db.pool())
    .await
    .unwrap();
    w.entries
        .undo_routine_completion(&serde_json::from_value(undone).unwrap())
        .await
        .unwrap();
    w.deliver().await;
    assert!(w.entries_of(ali, distance).await.is_empty());
}

#[tokio::test]
async fn r14_amounts_only_for_linked_trackers() {
    let w = World::new().await;
    let ali = Uuid::now_v7();
    let routine = w.routine(ali).await;
    let linked = w.tracker(ali, "Mesafe").await;
    let other = w.tracker(ali, "Kitap").await;
    w.link(ali, routine, &[linked]).await.unwrap();
    for amounts in [vec![(other, 1)], vec![(linked, 1), (linked, 2)]] {
        assert!(matches!(
            w.complete(ali, routine, day(20), &amounts).await,
            Err(AppError::Validation(_))
        ));
    }
    // Nothing was completed by the refused requests.
    let today = w
        .routines
        .days(
            ali,
            routine,
            routines::RoutineDaysQuery {
                from: Some(day(20)),
                to: Some(day(20)),
            },
        )
        .await
        .unwrap();
    assert_eq!(today[0].done, 0);
}

#[tokio::test]
async fn r14_members_follow_each_other_while_linked() {
    let w = World::new().await;
    let (ali, ayse, can) = (Uuid::now_v7(), Uuid::now_v7(), Uuid::now_v7());
    let routine = w.routine(ali).await;
    let distance = w.tracker(ali, "Mesafe").await;
    w.link(ali, routine, &[distance]).await.unwrap();
    let members = w.items.members(ali, routine, names).await.unwrap();
    assert_eq!(members.synced_with.len(), 1);
    assert_eq!(members.synced_with[0].id, distance);

    // Joining the routine joins the tracker; joining the tracker joins the routine.
    w.join(ali, ayse, routine).await;
    w.join(ali, can, distance).await;
    for item in [routine, distance] {
        assert!(w.items.get(ayse, item).await.is_ok());
        assert!(w.items.get(can, item).await.is_ok());
    }
    assert!(w.items.same_members(routine, distance).await.unwrap());

    // Ayşe completes and writes to the shared tracker.
    w.complete(ayse, routine, day(20), &[(distance, 3)])
        .await
        .unwrap();
    w.deliver().await;
    assert_eq!(
        w.entries_of(ali, distance).await,
        vec![(ayse, "3".into(), day(20))]
    );

    // Removed from the tracker: off the routine too. Leaving the routine: off the tracker.
    w.items.remove_member(ali, distance, ayse).await.unwrap();
    w.items.remove_member(can, routine, can).await.unwrap();
    for item in [routine, distance] {
        assert!(matches!(
            w.items.get(ayse, item).await,
            Err(AppError::NotFound)
        ));
        assert!(matches!(
            w.items.get(can, item).await,
            Err(AppError::NotFound)
        ));
    }

    // After unlinking, a new member stays on one item only.
    w.link(ali, routine, &[]).await.unwrap();
    w.join(ali, ayse, routine).await;
    assert!(matches!(
        w.items.get(ayse, distance).await,
        Err(AppError::NotFound)
    ));
}

async fn names(ids: Vec<Uuid>) -> Result<std::collections::HashMap<Uuid, String>, AppError> {
    Ok(ids.into_iter().map(|id| (id, String::new())).collect())
}
