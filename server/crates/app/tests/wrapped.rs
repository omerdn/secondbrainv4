//! Wrapped (T7.3.1, PRD OZ2–OZ4, V1–V12) against a real Postgres 17. Requires Docker (or
//! `TEST_DATABASE_URL`).

// Integration-test file: panics are the failure mechanism, including in helpers.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use access::{AccessConfig, AccessEngine};
use app::weekly::WeeklySummaries;
use app::wrapped::{WrappedPeriod, WrappedService};
use chrono::{NaiveDate, TimeZone, Utc};
use db::testing::TestDb;
use identity::Validate as _;
use identity::model::{ClientKind, RegisterRequest};
use identity::{EmailSettings, IdentityService};
use items::{
    CreateInvitationRequest, InvitationRole, ItemsAccessContext, ItemsService, SharingFuture,
    SharingPolicy,
};
use kernel::FixedClock;
use kernel::email::RecordingEmailSender;
use notebooks::collab::Collab;
use notebooks::process::ProcessPages;
use notifications::Notifications;
use routines::{CompleteRoutineRequest, CreateRoutineRequest, RoutinesService};
use tasks::CreateTaskRequest;
use uuid::Uuid;

/// Everyone may share with everyone.
struct Anyone;

impl SharingPolicy for Anyone {
    fn can_share(&self, _from: Uuid, _to: Uuid) -> SharingFuture<'_> {
        Box::pin(async { Ok(true) })
    }
}

fn day(d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 11, d).unwrap()
}

struct World {
    db: TestDb,
    clock: FixedClock,
    identity: IdentityService,
    routines: RoutinesService,
    tasks: tasks::TasksService,
    items: ItemsService,
    wrapped: WrappedService,
}

impl World {
    async fn new() -> Self {
        let db = TestDb::new().await;
        let pool = db.pool().clone();
        // Wednesday 18 November 2026, noon in Istanbul.
        let clock = FixedClock::new(Utc.with_ymd_and_hms(2026, 11, 18, 9, 0, 0).unwrap());
        let shared: kernel::SharedClock = Arc::new(clock.clone());
        let access = AccessEngine::new(ItemsAccessContext, AccessConfig::default());
        let items = ItemsService::new(pool.clone(), shared.clone(), access.clone())
            .with_sharing(Arc::new(Anyone));
        let identity = IdentityService::new(
            pool.clone(),
            shared.clone(),
            EmailSettings {
                sender: Arc::new(RecordingEmailSender::default()),
                web_url: "https://app.test".into(),
            },
        );
        let routines = RoutinesService::new(
            pool.clone(),
            shared.clone(),
            access.permissions(),
            items.clone(),
        );
        let tasks = tasks::TasksService::new(
            pool.clone(),
            shared.clone(),
            access.permissions(),
            items.clone(),
        );
        let goals = goals::GoalsService::new(
            pool.clone(),
            shared.clone(),
            access.permissions(),
            items.clone(),
        );
        let sessions = sessions::WorkSessions::new(
            pool.clone(),
            shared.clone(),
            access.permissions(),
            realtime::Notifier::default(),
        );
        let notebooks = notebooks::NotebooksService::new(
            pool.clone(),
            shared.clone(),
            access.clone(),
            items.clone(),
        );
        let process = ProcessPages::new(
            pool.clone(),
            notebooks,
            (items.clone(), identity.clone()),
            Collab::new(pool.clone(), shared.clone()),
            &access,
        );
        let today = today::TodayService::new(
            pool.clone(),
            shared.clone(),
            items.clone(),
            tasks.clone(),
            routines.clone(),
            goals,
            process,
            sessions.clone(),
        );
        let notifications =
            Notifications::new(pool.clone(), shared.clone(), realtime::Notifier::default());
        let weekly = WeeklySummaries {
            pool,
            clock: shared,
            identity: identity.clone(),
            items: items.clone(),
            routines: routines.clone(),
            sessions,
            today,
            notifications,
        };
        Self {
            db,
            clock,
            identity,
            routines,
            tasks,
            items,
            wrapped: WrappedService { summaries: weekly },
        }
    }

    async fn user(&self, email: &str, timezone: &str) -> Uuid {
        let request = RegisterRequest {
            email: email.into(),
            password: "correct horse".into(),
            username: None,
            display_name: Some("Ada".into()),
            client: ClientKind::Native,
            device: None,
            accepted_legal: identity::legal::current_acceptances(),
        }
        .validate()
        .unwrap();
        let (user, _) = self.identity.register(request).await.unwrap();
        sqlx::query("UPDATE users SET timezone = $2 WHERE id = $1")
            .bind(user.id.as_uuid())
            .bind(timezone)
            .execute(self.db.pool())
            .await
            .unwrap();
        user.id.as_uuid()
    }

    /// A daily routine started on the 1st, done on the 16th, 17th and 18th.
    async fn routine_done_three_days(&self, owner: Uuid) -> Uuid {
        let id = self
            .routines
            .create(
                owner,
                CreateRoutineRequest {
                    team: None,
                    title: "Su iç".into(),
                    description: None,
                    timezone: "Europe/Istanbul".into(),
                    rrule: "FREQ=DAILY".into(),
                    daily_target: None,
                    start_date: Some(day(1)),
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
        for d in [16, 17, 18] {
            self.routines
                .complete(
                    owner,
                    id,
                    CompleteRoutineRequest {
                        date: Some(day(d)),
                        count: None,
                        entries: None,
                    },
                )
                .await
                .unwrap();
        }
        id
    }

    /// A task with one subtask, owned by `owner`.
    async fn task(&self, owner: Uuid, title: &str) -> (Uuid, Uuid) {
        let task = self
            .tasks
            .create(
                owner,
                CreateTaskRequest {
                    title: title.into(),
                    description: None,
                    start_date: None,
                    due_date: None,
                    subtasks: Some(vec![tasks::CreateSubtaskRequest {
                        title: "Step".into(),
                    }]),
                    team: None,
                },
            )
            .await
            .unwrap();
        (task.item.id, task.subtasks[0].id)
    }

    async fn complete(&self, actor: Uuid, (task, subtask): (Uuid, Uuid)) {
        self.tasks
            .complete_subtask(actor, task, subtask)
            .await
            .unwrap();
    }

    /// `owner` shares `item` with `member` as an assignee, who accepts.
    async fn share(&self, owner: Uuid, item: Uuid, member: Uuid) {
        let invitation = self
            .items
            .invite(
                owner,
                item,
                CreateInvitationRequest {
                    to_user: member,
                    role: InvitationRole::Assignee,
                },
            )
            .await
            .unwrap();
        self.items
            .accept_invitation(member, invitation.id)
            .await
            .unwrap();
    }

    /// Wednesday 2 December 2026, 10:00 in Istanbul: November is the finished month.
    fn december(&self) {
        self.clock
            .set(Utc.with_ymd_and_hms(2026, 12, 2, 7, 0, 0).unwrap());
    }
}

#[tokio::test]
async fn oz2_oz3_last_months_wrapped_counts_tasks_routines_and_streaks() {
    let w = World::new().await;
    let ada = w.user("ada@example.com", "Europe/Istanbul").await;
    let routine = w.routine_done_three_days(ada).await;
    let first = w.task(ada, "Rapor").await;
    w.complete(ada, first).await;
    let second = w.task(ada, "Sunum").await;
    w.complete(ada, second).await;
    w.december();

    let wrapped = w.wrapped.wrapped(ada, WrappedPeriod::Month).await.unwrap();
    assert_eq!((wrapped.start, wrapped.end), (day(1), day(30)));
    assert_eq!(wrapped.tasks_completed, 2);
    assert_eq!(wrapped.routine_days_done, 3);
    assert_eq!(wrapped.routine_days_scheduled, 30);
    assert_eq!(wrapped.longest_streak, 3);
    assert_eq!(wrapped.longest_streak_routine, Some(routine));
    assert_eq!(wrapped.summary.routines[0].title, "Su iç");
    assert_eq!(wrapped.own, vec![routine]);
    assert!(!wrapped.empty);

    // The week before (23–29 November) had nothing; the year before even less.
    let week = w.wrapped.wrapped(ada, WrappedPeriod::Week).await.unwrap();
    assert_eq!((week.start, week.end), (day(23), day(29)));
    assert_eq!(week.tasks_completed, 0);
    assert_eq!(week.routine_days_done, 0);
    let year = w.wrapped.wrapped(ada, WrappedPeriod::Year).await.unwrap();
    assert_eq!(year.start, NaiveDate::from_ymd_opt(2025, 1, 1).unwrap());
    assert!(year.empty);
}

#[tokio::test]
async fn v9_oz4_only_what_the_user_sees_and_only_own_titles_for_the_image() {
    let w = World::new().await;
    let ada = w.user("ada@example.com", "Europe/Istanbul").await;
    let bob = w.user("bob@example.com", "Europe/Istanbul").await;
    // Bob's private work never reaches Ada's Wrapped (V1).
    let private = w.task(bob, "Bob'un gizli işi").await;
    w.complete(bob, private).await;
    w.routine_done_three_days(bob).await;
    // A routine Bob shares with Ada counts for her, but is not hers to put on the image (OZ4).
    let shared_routine = w.routine_done_three_days(bob).await;
    w.share(bob, shared_routine, ada).await;
    // A task Ada finished, then lost access to: it is no longer hers to see (V8, V9).
    let lost = w.task(bob, "Ortak iş").await;
    w.share(bob, lost.0, ada).await;
    w.complete(ada, lost).await;
    w.items.remove_member(bob, lost.0, ada).await.unwrap();
    w.december();

    let wrapped = w.wrapped.wrapped(ada, WrappedPeriod::Month).await.unwrap();
    assert_eq!(wrapped.tasks_completed, 0, "the lost task is not counted");
    let titles: Vec<&str> = wrapped
        .summary
        .routines
        .iter()
        .map(|r| r.title.as_str())
        .collect();
    assert_eq!(titles, ["Su iç"], "only the routine shared with her");
    assert_eq!(wrapped.summary.routines[0].routine_id, shared_routine);
    assert!(wrapped.own.is_empty(), "nothing on it is Ada's own");
    let json = serde_json::to_string(&wrapped).unwrap();
    assert!(!json.contains("gizli"));
    assert!(!json.contains("Ortak iş"));

    // Bob's own Wrapped has his task and both routines.
    let bobs = w.wrapped.wrapped(bob, WrappedPeriod::Month).await.unwrap();
    assert_eq!(bobs.tasks_completed, 1);
    assert_eq!(bobs.summary.routines.len(), 2);
    assert_eq!(bobs.own.len(), 2);
}
