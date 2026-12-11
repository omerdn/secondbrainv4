//! Shared routines: completion modes and the shared streak (T3.3.1, PRD R5, R10) against a real
//! Postgres 17. Requires Docker (or `TEST_DATABASE_URL`).

// Integration-test file: panics are the failure mechanism, including in helpers.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use access::{AccessConfig, AccessEngine, Relation, RelationTuple};
use chrono::{DateTime, NaiveDate, TimeZone, Utc};
use db::testing::TestDb;
use items::{ItemsAccessContext, ItemsService};
use kernel::FixedClock;
use routines::counts::CompletionMode;
use routines::{
    CompleteRoutineRequest, CreateRoutineRequest, RoutinesService, UpdateRoutineRequest,
};
use uuid::Uuid;

/// Friday 20 November 2026, noon in Istanbul.
fn now() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 11, 20, 9, 0, 0).unwrap()
}

fn day(d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 11, d).unwrap()
}

fn on(date: NaiveDate) -> CompleteRoutineRequest {
    CompleteRoutineRequest {
        date: Some(date),
        count: None,
        entries: None,
    }
}

struct World {
    db: TestDb,
    access: AccessEngine<ItemsAccessContext>,
    routines: RoutinesService,
    ali: Uuid,
    ayse: Uuid,
    can: Uuid,
}

impl World {
    async fn new() -> Self {
        let db = TestDb::new().await;
        let access = AccessEngine::new(ItemsAccessContext, AccessConfig::default());
        let clock = Arc::new(FixedClock::new(now()));
        let items = ItemsService::new(db.pool().clone(), clock.clone(), access.clone());
        let routines = RoutinesService::new(db.pool().clone(), clock, access.permissions(), items);
        Self {
            db,
            access,
            routines,
            ali: Uuid::now_v7(),
            ayse: Uuid::now_v7(),
            can: Uuid::now_v7(),
        }
    }

    /// Ali's daily routine with `target`, shared with Ayşe and Can as assignees.
    async fn shared(&self, mode: Option<CompletionMode>, target: i32) -> Uuid {
        let id = self
            .routines
            .create(
                self.ali,
                CreateRoutineRequest {
                    team: None,
                    title: "Bulaşık".into(),
                    description: None,
                    timezone: "Europe/Istanbul".into(),
                    rrule: "FREQ=DAILY".into(),
                    daily_target: Some(target),
                    start_date: Some(day(15)),
                    end_date: None,
                    reminder_times: None,
                    completion_mode: mode,
                    rotation: None,
                },
            )
            .await
            .unwrap()
            .item
            .id;
        let mut tx = self.db.pool().begin().await.unwrap();
        for person in [self.ayse, self.can] {
            self.access
                .grant(&mut tx, RelationTuple::new(id, Relation::Assignee, person))
                .await
                .unwrap();
        }
        tx.commit().await.unwrap();
        id
    }

    async fn mark(&self, who: Uuid, id: Uuid, date: NaiveDate) -> routines::RoutineDay {
        self.routines.complete(who, id, on(date)).await.unwrap()
    }
}

#[tokio::test]
async fn r5_in_a_shared_pool_one_person_is_enough_for_target_one() {
    let w = World::new().await;
    let id = w.shared(None, 1).await;
    assert_eq!(
        w.routines.routine(w.ali, id).await.unwrap().completion_mode,
        CompletionMode::Pool
    );
    let day = w.mark(w.can, id, day(20)).await;
    assert!(day.complete);
    assert_eq!((day.done, day.target), (1, 1));
}

#[tokio::test]
async fn r5_in_a_pool_everyone_adds_to_one_counter() {
    let w = World::new().await;
    let id = w.shared(Some(CompletionMode::Pool), 3).await;
    w.mark(w.ayse, id, day(20)).await;
    w.mark(w.can, id, day(20)).await;
    let day = w.mark(w.ayse, id, day(20)).await;
    assert_eq!((day.done, day.target, day.complete), (3, 3, true));
}

#[tokio::test]
async fn r5_each_person_must_reach_the_target_on_their_own() {
    let w = World::new().await;
    let id = w.shared(Some(CompletionMode::Individual), 1).await;
    let after_ayse = w.mark(w.ayse, id, day(20)).await;
    // The owner and two assignees, target 1 each: a third done.
    assert_eq!((after_ayse.done, after_ayse.target), (1, 3));
    assert!(!after_ayse.complete);
    // Ayşe doing it again does not cover Can.
    let again = w.mark(w.ayse, id, day(20)).await;
    assert_eq!((again.done, again.complete), (1, false));
    // The owner of a personal routine counts too (T7.7.7).
    let owner = w.mark(w.ali, id, day(20)).await;
    assert_eq!((owner.done, owner.complete), (2, false));
    let all = w.mark(w.can, id, day(20)).await;
    assert_eq!((all.done, all.target, all.complete), (3, 3, true));
    // Taking Can's mark back opens the day again.
    let undone = w
        .routines
        .undo_completion(
            w.can,
            id,
            routines::UndoCompletionQuery {
                date: Some(day(20)),
            },
        )
        .await
        .unwrap();
    assert!(!undone.complete);
}

#[tokio::test]
async fn r10_the_streak_is_shared_and_follows_the_mode() {
    let w = World::new().await;
    let id = w.shared(Some(CompletionMode::Individual), 1).await;
    for d in 17..=19 {
        w.mark(w.ali, id, day(d)).await;
        w.mark(w.ayse, id, day(d)).await;
        w.mark(w.can, id, day(d)).await;
    }
    // 17–19 complete for all: everyone sees the same streak (R10).
    for who in [w.ali, w.ayse, w.can] {
        let streak = w.routines.streak(who, id).await.unwrap();
        assert_eq!((streak.current, streak.today_pending), (3, true));
    }
    // Switching to a pool takes effect today; 17–19 keep their mode (R5a).
    let pool = UpdateRoutineRequest {
        completion_mode: Some(CompletionMode::Pool),
        ..UpdateRoutineRequest::default()
    };
    w.routines.update(w.ali, id, pool).await.unwrap();
    w.mark(w.ayse, id, day(20)).await;
    let streak = w.routines.streak(w.can, id).await.unwrap();
    assert_eq!((streak.current, streak.today_pending), (4, false));
    let days = w
        .routines
        .days(
            w.ali,
            id,
            routines::RoutineDaysQuery {
                from: Some(day(16)),
                to: Some(day(20)),
            },
        )
        .await
        .unwrap();
    assert_eq!(
        days.iter().map(|d| d.complete).collect::<Vec<_>>(),
        [false, true, true, true, true]
    );
}

#[tokio::test]
async fn r5_a_personal_routine_counts_its_owner() {
    let w = World::new().await;
    let id = w
        .routines
        .create(
            w.ali,
            CreateRoutineRequest {
                team: None,
                title: "Kitap".into(),
                description: None,
                timezone: "Europe/Istanbul".into(),
                rrule: "FREQ=DAILY".into(),
                daily_target: Some(2),
                start_date: Some(day(15)),
                end_date: None,
                reminder_times: None,
                completion_mode: Some(CompletionMode::Individual),
                rotation: None,
            },
        )
        .await
        .unwrap()
        .item
        .id;
    w.mark(w.ali, id, day(20)).await;
    let day = w.mark(w.ali, id, day(20)).await;
    assert_eq!((day.done, day.target, day.complete), (2, 2, true));
}

#[tokio::test]
async fn r5_r6_everyone_sees_who_did_what_and_strangers_see_nothing() {
    let w = World::new().await;
    let id = w.shared(Some(CompletionMode::Individual), 2).await;
    w.mark(w.ayse, id, day(19)).await;
    w.mark(w.ayse, id, day(20)).await;
    w.mark(w.can, id, day(20)).await;
    w.mark(w.ayse, id, day(20)).await;
    let range = || routines::RoutineDaysQuery {
        from: Some(day(18)),
        to: Some(day(20)),
    };
    let seen = w.routines.people_days(w.can, id, range()).await.unwrap();
    let mut responsible = seen.responsible.clone();
    responsible.sort();
    let mut expected = vec![w.ali, w.ayse, w.can];
    expected.sort();
    assert_eq!(responsible, expected);
    let mut on_20: Vec<(Uuid, i32)> = seen
        .days
        .iter()
        .filter(|d| d.date == day(20))
        .map(|d| (d.user_id, d.done))
        .collect();
    on_20.sort();
    let mut want = vec![(w.ayse, 2), (w.can, 1)];
    want.sort();
    assert_eq!(on_20, want);
    assert_eq!(
        seen.days.iter().filter(|d| d.date == day(19)).count(),
        1,
        "only Ayşe did something on the 19th"
    );
    assert!(
        seen.days.iter().all(|d| d.date != day(18)),
        "empty days are left out"
    );
    // V9: someone who cannot see the routine learns nothing, not even that it exists.
    assert!(matches!(
        w.routines.people_days(Uuid::now_v7(), id, range()).await,
        Err(kernel::AppError::NotFound)
    ));
}

/// Ali's routine with `target`, shared only with Ayşe as an assignee, in a shared pool.
async fn with_ayse(w: &World, target: i32) -> Uuid {
    let id = w
        .routines
        .create(
            w.ali,
            CreateRoutineRequest {
                team: None,
                title: "Yürüyüş".into(),
                description: None,
                timezone: "Europe/Istanbul".into(),
                rrule: "FREQ=DAILY".into(),
                daily_target: Some(target),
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
        .id;
    let mut tx = w.db.pool().begin().await.unwrap();
    w.access
        .grant(&mut tx, RelationTuple::new(id, Relation::Assignee, w.ayse))
        .await
        .unwrap();
    tx.commit().await.unwrap();
    id
}

fn mode(mode: CompletionMode) -> UpdateRoutineRequest {
    UpdateRoutineRequest {
        completion_mode: Some(mode),
        ..UpdateRoutineRequest::default()
    }
}

async fn days(w: &World, id: Uuid, from: u32, to: u32) -> Vec<(i32, i32, bool)> {
    w.routines
        .days(
            w.ali,
            id,
            routines::RoutineDaysQuery {
                from: Some(day(from)),
                to: Some(day(to)),
            },
        )
        .await
        .unwrap()
        .iter()
        .map(|d| (d.done, d.target, d.complete))
        .collect()
}

#[tokio::test]
async fn r5a_todays_marks_move_to_their_person_when_each_person_starts() {
    let w = World::new().await;
    let id = with_ayse(&w, 2).await;
    // A pool of 2: Ali did 1 of them.
    let half = w.mark(w.ali, id, day(20)).await;
    assert_eq!((half.done, half.target), (1, 2));
    w.routines
        .update(w.ali, id, mode(CompletionMode::Individual))
        .await
        .unwrap();
    // Each person from today: Ali's mark is his 1 of 2, not lost (the 0/2 bug).
    assert_eq!(days(&w, id, 20, 20).await, [(1, 4, false)]);
    let seen = w
        .routines
        .people_days(
            w.ali,
            id,
            routines::RoutineDaysQuery {
                from: Some(day(20)),
                to: Some(day(20)),
            },
        )
        .await
        .unwrap();
    assert!(seen.responsible.contains(&w.ali));
    assert_eq!(
        seen.days
            .iter()
            .map(|d| (d.user_id, d.done))
            .collect::<Vec<_>>(),
        [(w.ali, 1)]
    );
    // Ali completes his 2 of 2, Ayşe hers: the day is complete.
    let ali = w.mark(w.ali, id, day(20)).await;
    assert_eq!((ali.done, ali.target, ali.complete), (2, 4, false));
    w.mark(w.ayse, id, day(20)).await;
    let done = w.mark(w.ayse, id, day(20)).await;
    assert_eq!((done.done, done.target, done.complete), (4, 4, true));
}

#[tokio::test]
async fn r5a_r9_a_mode_change_leaves_past_days_and_the_streak() {
    let w = World::new().await;
    let id = with_ayse(&w, 1).await;
    // A pool of 1: Ayşe alone completes the 17th to the 19th.
    for d in 17..=19 {
        w.mark(w.ayse, id, day(d)).await;
    }
    let before = days(&w, id, 16, 19).await;
    assert_eq!(
        before.iter().map(|d| d.2).collect::<Vec<_>>(),
        [false, true, true, true]
    );
    w.routines
        .update(w.ali, id, mode(CompletionMode::Individual))
        .await
        .unwrap();
    // Read under each-person mode they would be half done; they keep their pool (R5a).
    assert_eq!(days(&w, id, 16, 19).await, before);
    let streak = w.routines.streak(w.ali, id).await.unwrap();
    assert_eq!((streak.current, streak.today_pending), (3, true));
    // Today is each person's: Ayşe alone is not enough.
    let today = w.mark(w.ayse, id, day(20)).await;
    assert_eq!((today.done, today.target, today.complete), (1, 2, false));
    // Changing back the same day replaces today's mode; the past still does not move.
    w.routines
        .update(w.ali, id, mode(CompletionMode::Pool))
        .await
        .unwrap();
    assert_eq!(days(&w, id, 16, 20).await[..4], before[..]);
    assert_eq!(days(&w, id, 20, 20).await, [(1, 1, true)]);
    let streak = w.routines.streak(w.ali, id).await.unwrap();
    assert_eq!((streak.current, streak.today_pending), (4, false));
}

#[tokio::test]
async fn r5a_a_routine_without_a_mode_history_keeps_its_current_mode() {
    let w = World::new().await;
    let id = w.shared(Some(CompletionMode::Individual), 1).await;
    // As an older server leaves it during a deploy.
    sqlx::query("DELETE FROM routine_completion_modes WHERE routine_id = $1")
        .bind(id)
        .execute(w.db.pool())
        .await
        .unwrap();
    let day = w.mark(w.ayse, id, day(20)).await;
    assert_eq!((day.done, day.target, day.complete), (1, 3, false));
}

// --- T7.7.8: the shared routine matrix (PRD R5, R5a, R6, R7, R9, R10) --------------------------
//
// The expected results were approved by the owner on #518 (2026-12-11). Membership is not kept by
// date: a member counts as if they had always been on the routine, from the day they join. So
// in each-person mode a join or a removal also re-reads past days with the members of today.

fn undo_on(date: NaiveDate) -> routines::UndoCompletionQuery {
    routines::UndoCompletionQuery { date: Some(date) }
}

async fn revoke(w: &World, id: Uuid, person: Uuid) {
    let mut tx = w.db.pool().begin().await.unwrap();
    w.access
        .revoke(&mut tx, RelationTuple::new(id, Relation::Assignee, person))
        .await
        .unwrap();
    tx.commit().await.unwrap();
}

async fn join(w: &World, id: Uuid, person: Uuid) {
    let mut tx = w.db.pool().begin().await.unwrap();
    w.access
        .grant(&mut tx, RelationTuple::new(id, Relation::Assignee, person))
        .await
        .unwrap();
    tx.commit().await.unwrap();
}

#[tokio::test]
async fn matrix_each_person_to_pool_sums_todays_marks_and_keeps_past_days() {
    let w = World::new().await;
    // Each person from the start: Ali, Ayşe and Can must each do 1.
    let id = w.shared(Some(CompletionMode::Individual), 1).await;
    w.mark(w.ayse, id, day(19)).await;
    w.mark(w.ali, id, day(20)).await;
    assert_eq!(days(&w, id, 19, 20).await, [(1, 3, false), (1, 3, false)]);
    w.routines
        .update(w.ali, id, mode(CompletionMode::Pool))
        .await
        .unwrap();
    // Today becomes a pool of 1 that Ali's mark fills; yesterday stays each person's.
    assert_eq!(days(&w, id, 19, 20).await, [(1, 3, false), (1, 1, true)]);
    // A mark three days back is read with that day's mode.
    let back = w.mark(w.ayse, id, day(17)).await;
    assert_eq!((back.done, back.target, back.complete), (1, 3, false));
}

#[tokio::test]
async fn matrix_a_pool_takes_a_new_members_marks_and_keeps_its_target() {
    let w = World::new().await;
    let id = with_ayse(&w, 2).await;
    w.mark(w.ali, id, day(20)).await;
    join(&w, id, w.can).await;
    // The target stays 2; Can's mark adds to the one counter.
    let today = w.mark(w.can, id, day(20)).await;
    assert_eq!((today.done, today.target, today.complete), (2, 2, true));
    // Three days back too, though Can was not on the routine then.
    let back = w.mark(w.can, id, day(17)).await;
    assert_eq!((back.done, back.target), (1, 2));
}

#[tokio::test]
async fn matrix_each_person_counts_a_new_member_from_the_day_they_join() {
    let w = World::new().await;
    let id = with_ayse(&w, 1).await;
    w.routines
        .update(w.ali, id, mode(CompletionMode::Individual))
        .await
        .unwrap();
    for person in [w.ali, w.ayse] {
        w.mark(person, id, day(20)).await;
    }
    assert_eq!(days(&w, id, 20, 20).await, [(2, 2, true)]);
    join(&w, id, w.can).await;
    // Owner decision: Can counts from today, so today waits for Can.
    assert_eq!(days(&w, id, 20, 20).await, [(2, 3, false)]);
    let done = w.mark(w.can, id, day(20)).await;
    assert_eq!((done.done, done.target, done.complete), (3, 3, true));
    // Accepted: membership is not kept by date, so past days are read with today's members.
    let past = days(&w, id, 20, 20).await;
    assert_eq!(past, [(3, 3, true)]);
}

#[tokio::test]
async fn matrix_a_removed_member_keeps_their_pool_marks_and_cannot_mark_again() {
    let w = World::new().await;
    let id = with_ayse(&w, 2).await;
    w.mark(w.ayse, id, day(20)).await;
    w.mark(w.ayse, id, day(19)).await;
    revoke(&w, id, w.ayse).await;
    // Work done is not erased (R6).
    assert_eq!(days(&w, id, 19, 20).await, [(1, 2, false), (1, 2, false)]);
    assert!(matches!(
        w.routines.complete(w.ayse, id, on(day(20))).await,
        Err(kernel::AppError::NotFound)
    ));
    // The owner can still mark three days back.
    let back = w.mark(w.ali, id, day(17)).await;
    assert_eq!((back.done, back.target), (1, 2));
}

#[tokio::test]
async fn matrix_each_person_stops_counting_a_removed_member_from_today() {
    let w = World::new().await;
    let id = w.shared(Some(CompletionMode::Individual), 1).await;
    // Ali and Ayşe did theirs today, Can did not.
    for person in [w.ali, w.ayse] {
        w.mark(person, id, day(20)).await;
    }
    assert_eq!(days(&w, id, 20, 20).await, [(2, 3, false)]);
    revoke(&w, id, w.can).await;
    // Owner decision: Can is not counted from today, so today is complete.
    assert_eq!(days(&w, id, 20, 20).await, [(2, 2, true)]);
}

#[tokio::test]
async fn matrix_undo_reopens_the_day_and_moves_the_streak() {
    let w = World::new().await;
    let id = with_ayse(&w, 1).await;
    for d in 18..=20 {
        w.mark(w.ayse, id, day(d)).await;
    }
    let streak = w.routines.streak(w.ali, id).await.unwrap();
    assert_eq!((streak.current, streak.today_pending), (3, false));
    // Today taken back: the day reopens and waits, the streak is not broken yet.
    let today = w
        .routines
        .undo_completion(w.ayse, id, undo_on(day(20)))
        .await
        .unwrap();
    assert_eq!((today.done, today.target, today.complete), (0, 1, false));
    let streak = w.routines.streak(w.ali, id).await.unwrap();
    assert_eq!((streak.current, streak.today_pending), (2, true));
    // Yesterday taken back: the streak breaks there.
    w.routines
        .undo_completion(w.ayse, id, undo_on(day(19)))
        .await
        .unwrap();
    let streak = w.routines.streak(w.ali, id).await.unwrap();
    assert_eq!(streak.current, 0);
    // Three days back can be taken back, four cannot (R7).
    assert!(
        w.routines
            .undo_completion(w.ayse, id, undo_on(day(17)))
            .await
            .is_ok()
    );
    assert!(matches!(
        w.routines
            .undo_completion(w.ayse, id, undo_on(day(16)))
            .await,
        Err(kernel::AppError::Validation(_))
    ));
}

#[tokio::test]
async fn matrix_undo_takes_back_only_ones_own_mark() {
    let w = World::new().await;
    let id = with_ayse(&w, 2).await;
    w.routines
        .update(w.ali, id, mode(CompletionMode::Individual))
        .await
        .unwrap();
    w.mark(w.ayse, id, day(20)).await;
    w.mark(w.ali, id, day(20)).await;
    // Ali's undo takes back his own mark, never Ayşe's.
    let after = w
        .routines
        .undo_completion(w.ali, id, undo_on(day(20)))
        .await
        .unwrap();
    assert_eq!((after.done, after.target), (1, 4));
    let again = w
        .routines
        .undo_completion(w.ali, id, undo_on(day(20)))
        .await
        .unwrap();
    assert_eq!(again.done, 1, "nothing of Ali's is left; Ayşe's stays");
}
