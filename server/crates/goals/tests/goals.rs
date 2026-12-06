//! Goals and goal links (T2.3.1, PRD D1-D3, V4, V9) against a real Postgres 17. Requires Docker
//! (or `TEST_DATABASE_URL`).

// Integration-test file: panics are the failure mechanism, including in helpers.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use access::{AccessConfig, AccessEngine, Relation, RelationTuple};
use chrono::{DateTime, NaiveDate, TimeZone, Utc};
use db::testing::TestDb;
use goals::{CreateGoalRequest, Goal, GoalProgressQuery, GoalsService, UpdateGoalRequest};
use items::{ItemsAccessContext, ItemsService, NewItem};
use kernel::{AppError, FixedClock};
use tracking::{DateRange, Progress, ProgressFuture, ProgressProvider};
use uuid::Uuid;

fn now() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 11, 26, 12, 0, 0).unwrap()
}

fn day(d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 12, d).unwrap()
}

fn request(start: Option<NaiveDate>, end: Option<NaiveDate>) -> CreateGoalRequest {
    CreateGoalRequest {
        team: None,
        title: "Kitap".into(),
        description: None,
        start_date: start,
        end_date: end,
    }
}

/// Answers with fixed figures per item and remembers the ranges it was asked about.
#[derive(Default)]
struct Fixed {
    figures: Mutex<HashMap<Uuid, Progress>>,
    asked: Mutex<Vec<(Uuid, DateRange, NaiveDate)>>,
}

impl Fixed {
    fn set(&self, item: Uuid, done: f64, total: f64, expected_to_date: f64) {
        self.figures.lock().unwrap().insert(
            item,
            Progress {
                done,
                total,
                expected_to_date,
            },
        );
    }
}

impl ProgressProvider for Fixed {
    fn progress(&self, item: Uuid, range: DateRange, today: NaiveDate) -> ProgressFuture<'_> {
        self.asked.lock().unwrap().push((item, range, today));
        let found = self.figures.lock().unwrap().get(&item).copied();
        Box::pin(async move { found.ok_or(AppError::NotFound) })
    }
}

struct World {
    db: TestDb,
    fixed: Arc<Fixed>,
    access: AccessEngine<ItemsAccessContext>,
    items: ItemsService,
    goals: GoalsService,
    ali: Uuid,
    ayse: Uuid,
}

impl World {
    async fn new() -> Self {
        let db = TestDb::new().await;
        let access = AccessEngine::new(ItemsAccessContext, AccessConfig::default());
        let clock = Arc::new(FixedClock::new(now()));
        let items = ItemsService::new(db.pool().clone(), clock.clone(), access.clone());
        let fixed = Arc::new(Fixed::default());
        let goals = GoalsService::new(
            db.pool().clone(),
            clock,
            access.permissions(),
            items.clone(),
        )
        .with_progress("task", fixed.clone())
        .with_progress("routine", fixed.clone());
        Self {
            db,
            fixed,
            access,
            items,
            goals,
            ali: Uuid::now_v7(),
            ayse: Uuid::now_v7(),
        }
    }

    async fn goal(&self) -> Goal {
        self.goals
            .create(self.ali, request(Some(day(1)), Some(day(31))))
            .await
            .unwrap()
    }

    async fn item(&self, owner: Uuid, kind: &str) -> Uuid {
        self.items
            .create(
                owner,
                NewItem {
                    kind: kind.into(),
                    title: format!("a {kind}"),
                    description: None,
                },
            )
            .await
            .unwrap()
            .id
    }

    async fn grant(&self, tuple: RelationTuple) {
        let mut tx = self.db.pool().begin().await.unwrap();
        self.access.grant(&mut tx, tuple).await.unwrap();
        tx.commit().await.unwrap();
    }
}

fn kinds(goal: &Goal) -> Vec<(&str, bool)> {
    goal.links
        .iter()
        .map(|l| (l.item.kind.as_str(), l.contributes))
        .collect()
}

#[tokio::test]
async fn d1_start_and_end_dates_are_required() {
    let w = World::new().await;
    for (start, end) in [
        (None, Some(day(2))),
        (Some(day(1)), None),
        (None, None),
        (Some(day(3)), Some(day(2))),
    ] {
        assert!(matches!(
            w.goals.create(w.ali, request(start, end)).await,
            Err(AppError::Validation(_))
        ));
    }
    let goal = w.goal().await;
    assert_eq!((goal.start_date, goal.end_date), (day(1), day(31)));
    assert_eq!(goal.item.kind, "goal");
    assert!(goal.links.is_empty());
    assert_eq!(w.goals.goal(w.ali, goal.item.id).await.unwrap(), goal);
}

#[tokio::test]
async fn d1_dates_move_but_never_clear_or_cross() {
    let w = World::new().await;
    let id = w.goal().await.item.id;
    let moved = w
        .goals
        .update(
            w.ali,
            id,
            UpdateGoalRequest {
                start_date: None,
                end_date: Some(day(10)),
            },
        )
        .await
        .unwrap();
    assert_eq!((moved.start_date, moved.end_date), (day(1), day(10)));
    let crossed = UpdateGoalRequest {
        start_date: Some(day(11)),
        end_date: None,
    };
    assert!(matches!(
        w.goals.update(w.ali, id, crossed).await,
        Err(AppError::Validation(_))
    ));
    assert!(matches!(
        w.goals
            .update(w.ali, id, UpdateGoalRequest::default())
            .await,
        Err(AppError::Validation(_))
    ));
}

#[tokio::test]
async fn d2_tasks_routines_trackers_and_pages_link_and_pages_do_not_count() {
    let w = World::new().await;
    let goal = w.goal().await.item.id;
    for kind in ["task", "routine", "tracker", "page"] {
        let item = w.item(w.ali, kind).await;
        w.goals.link(w.ali, goal, item).await.unwrap();
    }
    let read = w.goals.goal(w.ali, goal).await.unwrap();
    let mut linked = kinds(&read);
    linked.sort();
    assert_eq!(
        linked,
        vec![
            ("page", false),
            ("routine", true),
            ("task", true),
            ("tracker", true),
        ]
    );
    // Neither a goal nor a notebook can be linked.
    for kind in ["goal", "notebook"] {
        let other = w.item(w.ali, kind).await;
        assert!(matches!(
            w.goals.link(w.ali, goal, other).await,
            Err(AppError::Validation(_))
        ));
    }
}

#[tokio::test]
async fn d3_links_carry_no_weight_and_old_weights_are_not_read() {
    let w = World::new().await;
    let goal = w.goal().await.item.id;
    let task = w.item(w.ali, "task").await;
    let routine = w.item(w.ali, "routine").await;
    w.goals.link(w.ali, goal, task).await.unwrap();
    // Linking again does not duplicate the link.
    let again = w.goals.link(w.ali, goal, task).await.unwrap();
    assert_eq!(again.links.len(), 1);
    w.goals.link(w.ali, goal, routine).await.unwrap();
    // A weight stored before D3 changed is ignored: both items count the same.
    sqlx::query(
        "INSERT INTO goal_links (goal_id, item_id, weight, updated_at) VALUES ($1, $2, 9, now())",
    )
    .bind(goal)
    .bind(routine)
    .execute(w.db.pool())
    .await
    .unwrap();
    w.fixed.set(task, 1.0, 1.0, 1.0);
    w.fixed.set(routine, 0.0, 10.0, 10.0);
    let today = NaiveDate::from_ymd_opt(2026, 11, 26).unwrap();
    let p = w.goals.progress(w.ali, goal, on(today)).await.unwrap();
    assert!(close(p.actual, 0.5));
    assert!(p.items.iter().all(|i| close(i.share, 0.5)));
    let removed = w.goals.unlink(w.ali, goal, task).await.unwrap();
    assert_eq!(kinds(&removed), vec![("routine", true)]);
    // Removing twice is harmless.
    w.goals.unlink(w.ali, goal, task).await.unwrap();
}

#[tokio::test]
async fn v9_links_to_items_the_viewer_cannot_see_are_not_shown_or_counted() {
    let w = World::new().await;
    let goal = w.goal().await.item.id;
    let private = w.item(w.ali, "task").await;
    w.goals.link(w.ali, goal, private).await.unwrap();
    w.grant(RelationTuple::new(goal, Relation::Watcher, w.ayse))
        .await;
    let seen = w.goals.goal(w.ayse, goal).await.unwrap();
    assert!(seen.links.is_empty());
    // Once Ayşe can see the task, the link appears.
    w.grant(RelationTuple::new(private, Relation::Watcher, w.ayse))
        .await;
    let seen = w.goals.goal(w.ayse, goal).await.unwrap();
    assert_eq!(kinds(&seen), vec![("task", true)]);
}

#[tokio::test]
async fn linking_needs_edit_on_the_goal_and_sight_of_the_item() {
    let w = World::new().await;
    let goal = w.goal().await.item.id;
    let hers = w.item(w.ayse, "task").await;
    // Ali cannot see Ayşe's task: it is not found, not forbidden (V9).
    assert!(matches!(
        w.goals.link(w.ali, goal, hers).await,
        Err(AppError::NotFound)
    ));
    // Seeing the goal is not enough to add to it.
    w.grant(RelationTuple::new(goal, Relation::Watcher, w.ayse))
        .await;
    assert!(matches!(
        w.goals.link(w.ayse, goal, hers).await,
        Err(AppError::Forbidden)
    ));
    assert!(matches!(
        w.goals
            .update(
                w.ayse,
                goal,
                UpdateGoalRequest {
                    start_date: Some(day(2)),
                    end_date: None
                }
            )
            .await,
        Err(AppError::Forbidden)
    ));
    // A stranger learns nothing.
    let stranger = Uuid::now_v7();
    assert!(matches!(
        w.goals.goal(stranger, goal).await,
        Err(AppError::NotFound)
    ));
    assert!(matches!(
        w.goals.link(stranger, goal, hers).await,
        Err(AppError::NotFound)
    ));
    assert!(matches!(
        w.goals.unlink(stranger, goal, hers).await,
        Err(AppError::NotFound)
    ));
}

#[tokio::test]
async fn an_item_of_another_kind_is_not_a_goal_and_a_trashed_goal_is_frozen() {
    let w = World::new().await;
    let task = w.item(w.ali, "task").await;
    assert!(matches!(
        w.goals.goal(w.ali, task).await,
        Err(AppError::NotFound)
    ));
    let goal = w.goal().await.item.id;
    w.items.set_trashed(w.ali, goal, true).await.unwrap();
    assert!(matches!(
        w.goals.link(w.ali, goal, task).await,
        Err(AppError::Conflict(_))
    ));
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

fn on(today: NaiveDate) -> GoalProgressQuery {
    GoalProgressQuery { today: Some(today) }
}

#[tokio::test]
async fn d3_d4_d6_progress_is_the_plain_mean_with_its_breakdown() {
    let w = World::new().await;
    let goal = w.goal().await.item.id;
    let task = w.item(w.ali, "task").await;
    let routine = w.item(w.ali, "routine").await;
    let page = w.item(w.ali, "page").await;
    let tracker = w.item(w.ali, "tracker").await;
    w.goals.link(w.ali, goal, task).await.unwrap();
    w.goals.link(w.ali, goal, routine).await.unwrap();
    w.goals.link(w.ali, goal, page).await.unwrap();
    w.goals.link(w.ali, goal, tracker).await.unwrap();
    // The task is half done and on plan; the routine is a quarter done but should be at half.
    w.fixed.set(task, 1.0, 2.0, 1.0);
    w.fixed.set(routine, 5.0, 20.0, 10.0);
    // NOW is 26 November; the goal runs through December, so the caller's day is accepted
    // only near the server's.
    let today = NaiveDate::from_ymd_opt(2026, 11, 26).unwrap();
    let p = w.goals.progress(w.ali, goal, on(today)).await.unwrap();
    // D3: the routine, though larger, weighs as much as the task.
    assert!(close(p.actual, (0.5 + 0.25) / 2.0));
    assert!(close(p.expected, 0.5));
    assert!(close(p.pace, p.actual / 0.5));
    // D6: each item is explained; the page is left out (D2) and the tracker, which has no
    // provider here, has not started.
    let by_kind: HashMap<&str, &goals::GoalItemProgress> =
        p.items.iter().map(|i| (i.item.kind.as_str(), i)).collect();
    assert_eq!(p.items.len(), 3);
    assert!(!by_kind.contains_key("page"));
    assert!(by_kind["tracker"].not_started);
    assert!(close(by_kind["routine"].share, 0.5));
    assert!(close(by_kind["task"].share, 0.5));
    assert_eq!(by_kind["tracker"].share, 0.0);
    assert!(close(by_kind["routine"].contribution, 0.5 * 0.25));
    assert!(close(by_kind["task"].actual, 0.5));
    let sum: f64 = p.items.iter().map(|i| i.contribution).sum();
    assert!(close(sum, p.actual));
    // D5: every provider is asked about the goal's whole range, and about the caller's day.
    let asked = w.fixed.asked.lock().unwrap().clone();
    assert!(asked.iter().all(|(_, range, asked_on)| {
        (range.start(), range.end()) == (day(1), day(31)) && *asked_on == today
    }));
}

#[tokio::test]
async fn v9_hidden_items_do_not_move_the_progress() {
    let w = World::new().await;
    let goal = w.goal().await.item.id;
    let shown = w.item(w.ali, "task").await;
    let hidden = w.item(w.ali, "task").await;
    w.goals.link(w.ali, goal, shown).await.unwrap();
    w.goals.link(w.ali, goal, hidden).await.unwrap();
    w.fixed.set(shown, 1.0, 1.0, 1.0);
    w.fixed.set(hidden, 0.0, 1.0, 1.0);
    w.grant(RelationTuple::new(goal, Relation::Watcher, w.ayse))
        .await;
    w.grant(RelationTuple::new(shown, Relation::Watcher, w.ayse))
        .await;
    let today = NaiveDate::from_ymd_opt(2026, 11, 26).unwrap();
    let hers = w.goals.progress(w.ayse, goal, on(today)).await.unwrap();
    assert_eq!(hers.items.len(), 1);
    assert!(close(hers.actual, 1.0));
    let his = w.goals.progress(w.ali, goal, on(today)).await.unwrap();
    assert!(close(his.actual, 0.5));
    assert!(matches!(
        w.goals
            .progress(Uuid::now_v7(), goal, GoalProgressQuery::default())
            .await,
        Err(AppError::NotFound)
    ));
}

#[tokio::test]
async fn progress_takes_the_callers_day_within_a_day_of_the_server() {
    let w = World::new().await;
    let goal = w.goal().await.item.id;
    let p = w
        .goals
        .progress(w.ali, goal, GoalProgressQuery::default())
        .await
        .unwrap();
    assert_eq!(p.today, now().date_naive());
    assert_eq!((p.actual, p.expected, p.pace), (0.0, 0.0, 1.0));
    let far = NaiveDate::from_ymd_opt(2026, 11, 29).unwrap();
    assert!(matches!(
        w.goals.progress(w.ali, goal, on(far)).await,
        Err(AppError::Validation(_))
    ));
}

#[tokio::test]
async fn h3_c1_active_and_overlapping_goals_are_the_callers_live_ones_in_range() {
    let w = World::new().await;
    let nov = |d: u32| NaiveDate::from_ymd_opt(2026, 11, d).unwrap();
    let make = |start: NaiveDate, end: NaiveDate| {
        let goals = w.goals.clone();
        let ali = w.ali;
        async move {
            goals
                .create(ali, request(Some(start), Some(end)))
                .await
                .unwrap()
                .item
                .id
        }
    };
    // NOW is 26 November.
    let long = make(nov(1), day(31)).await;
    let short = make(nov(20), nov(30)).await;
    let future = make(day(1), day(31)).await;
    let past = make(nov(1), nov(10)).await;
    let archived = make(nov(1), nov(30)).await;
    let trashed = make(nov(1), nov(30)).await;
    w.items.set_archived(w.ali, archived, true).await.unwrap();
    w.items.set_trashed(w.ali, trashed, true).await.unwrap();
    let task = w.item(w.ali, "task").await;
    w.goals.link(w.ali, short, task).await.unwrap();
    w.fixed.set(task, 1.0, 2.0, 2.0);

    // H3: running today, ending soonest first, with progress; at most `limit`.
    let active = w.goals.active(w.ali, nov(26), 10).await.unwrap();
    let ids: Vec<Uuid> = active.iter().map(|g| g.item.id).collect();
    assert_eq!(ids, vec![short, long]);
    assert!(close(active[0].actual, 0.5));
    assert!(close(active[0].pace, 0.5));
    assert_eq!(active[1].pace, 1.0);
    assert_eq!(w.goals.active(w.ali, nov(26), 1).await.unwrap().len(), 1);
    assert!(matches!(
        w.goals.active(w.ali, nov(29), 10).await,
        Err(AppError::Validation(_))
    ));

    // C1: touching the range, starting first; past, archived and trashed goals are left out.
    let spans = w
        .goals
        .overlapping(w.ali, nov(25), day(2), 10)
        .await
        .unwrap();
    let ids: Vec<Uuid> = spans.iter().map(|g| g.item.id).collect();
    assert_eq!(ids, vec![long, short, future]);
    assert!(!ids.contains(&past));
    assert_eq!(spans[1].start_date, nov(20));
    assert_eq!(
        w.goals
            .overlapping(w.ali, nov(25), day(2), 2)
            .await
            .unwrap()
            .len(),
        2
    );

    // Someone who can see nothing gets nothing (V9).
    assert!(
        w.goals
            .active(w.ayse, nov(26), 10)
            .await
            .unwrap()
            .is_empty()
    );
    assert!(
        w.goals
            .overlapping(w.ayse, nov(1), day(31), 10)
            .await
            .unwrap()
            .is_empty()
    );
}
