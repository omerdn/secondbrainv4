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
    // D3: both items count the same.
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
    // Cem's task, shared with Ali: linked under K2 while they were the goal's only members.
    let cem = Uuid::now_v7();
    let private = w.item(cem, "task").await;
    w.grant(RelationTuple::new(private, Relation::Watcher, w.ali))
        .await;
    w.grant(RelationTuple::new(goal, Relation::Watcher, cem))
        .await;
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
    // Cem's task, shared with Ali, linked under K2 before Ayşe joins: she does not see it (D10).
    let cem = Uuid::now_v7();
    let hidden = w.item(cem, "task").await;
    w.grant(RelationTuple::new(hidden, Relation::Watcher, w.ali))
        .await;
    w.grant(RelationTuple::new(goal, Relation::Watcher, cem))
        .await;
    w.goals.link(w.ali, goal, hidden).await.unwrap();
    w.grant(RelationTuple::new(shown, Relation::Watcher, cem))
        .await;
    w.goals.link(w.ali, goal, shown).await.unwrap();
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

// --- D11: marked done by hand (T7.8.22) ---

fn first_page() -> kernel::pagination::PageRequest {
    kernel::pagination::PageRequest {
        limit: 50,
        cursor: None,
    }
}

impl World {
    async fn completions(&self, goal: Uuid) -> usize {
        self.items
            .item_activity(self.ali, goal, &first_page())
            .await
            .unwrap()
            .items
            .iter()
            .filter(|a| a.kind == items::ActivityKind::Completed)
            .count()
    }

    async fn with_status(&self, status: &str) -> Vec<Uuid> {
        let filter = items::ItemFilter {
            kinds: Some(vec!["goal".into()]),
            statuses: Some(vec![status.into()]),
            ..items::ItemFilter::default()
        };
        self.items
            .filter_items(self.ali, &filter, &first_page())
            .await
            .unwrap()
            .items
            .iter()
            .map(|i| i.id)
            .collect()
    }
}

#[tokio::test]
async fn d11_completing_is_recorded_once_and_changes_no_figure() {
    let w = World::new().await;
    let goal = w.goal().await;
    let id = goal.item.id;
    assert_eq!(goal.completed_at, None);
    assert_eq!(w.with_status("open").await, vec![id]);
    let task = w.item(w.ali, "task").await;
    w.goals.link(w.ali, id, task).await.unwrap();
    w.fixed.set(task, 1.0, 4.0, 2.0);
    let before = w
        .goals
        .progress(w.ali, id, GoalProgressQuery::default())
        .await
        .unwrap();

    let done = w.goals.set_completed(w.ali, id, true).await.unwrap();
    assert_eq!(done.completed_at, Some(now()));
    assert_eq!(done.links.len(), 1);
    assert_eq!(w.with_status("done").await, vec![id]);
    assert!(w.with_status("open").await.is_empty());
    let after = w
        .goals
        .progress(w.ali, id, GoalProgressQuery::default())
        .await
        .unwrap();
    assert!(close(after.actual, before.actual) && close(after.pace, before.pace));

    // A repeat keeps the first time and writes no second event (A1).
    let again = w.goals.set_completed(w.ali, id, true).await.unwrap();
    assert_eq!(again.completed_at, Some(now()));
    assert_eq!(w.completions(id).await, 1);

    // Open again, twice: the same either way, and nothing more is recorded.
    for _ in 0..2 {
        let open = w.goals.set_completed(w.ali, id, false).await.unwrap();
        assert_eq!(open.completed_at, None);
    }
    assert_eq!(w.with_status("open").await, vec![id]);
    assert_eq!(w.completions(id).await, 1);
}

#[tokio::test]
async fn d11_owner_and_assignees_complete_and_nobody_else() {
    let w = World::new().await;
    let goal = w.goal().await.item.id;
    for completed in [true, false] {
        assert!(matches!(
            w.goals.set_completed(w.ayse, goal, completed).await,
            Err(AppError::NotFound)
        ));
    }
    w.grant(RelationTuple::new(goal, Relation::Watcher, w.ayse))
        .await;
    assert!(matches!(
        w.goals.set_completed(w.ayse, goal, true).await,
        Err(AppError::Forbidden)
    ));
    let can = Uuid::now_v7();
    w.grant(RelationTuple::new(goal, Relation::Assignee, can))
        .await;
    assert!(
        w.goals
            .set_completed(can, goal, true)
            .await
            .unwrap()
            .completed_at
            .is_some()
    );
    w.goals.set_completed(can, goal, false).await.unwrap();

    // Another kind is not a goal, and a trashed goal is frozen.
    let task = w.item(w.ali, "task").await;
    assert!(matches!(
        w.goals.set_completed(w.ali, task, true).await,
        Err(AppError::NotFound)
    ));
    w.items.set_trashed(w.ali, goal, true).await.unwrap();
    assert!(matches!(
        w.goals.set_completed(w.ali, goal, true).await,
        Err(AppError::Conflict(_))
    ));
}

#[tokio::test]
async fn d11_h3_a_completed_goal_is_not_active_until_opened_again() {
    let w = World::new().await;
    let nov = |d: u32| NaiveDate::from_ymd_opt(2026, 11, d).unwrap();
    let goal = w
        .goals
        .create(w.ali, request(Some(nov(1)), Some(nov(30))))
        .await
        .unwrap()
        .item
        .id;
    assert_eq!(w.goals.active(w.ali, nov(26), 10).await.unwrap().len(), 1);
    w.goals.set_completed(w.ali, goal, true).await.unwrap();
    assert!(w.goals.active(w.ali, nov(26), 10).await.unwrap().is_empty());
    // The calendar still shows its range (C1).
    let spans = w.goals.overlapping(w.ali, nov(1), nov(30), 10).await;
    assert_eq!(spans.unwrap().len(), 1);
    w.goals.set_completed(w.ali, goal, false).await.unwrap();
    assert_eq!(w.goals.active(w.ali, nov(26), 10).await.unwrap().len(), 1);
}

// --- D8, D9: who may link what, and membership through a goal (T7.7.23, ADR-0029) ---

fn refusal(result: Result<Goal, AppError>) -> kernel::FieldErrorCode {
    match result {
        Err(AppError::Validation(errors)) => errors.errors()[0].code,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

impl World {
    async fn revoke(&self, tuple: RelationTuple) {
        let mut tx = self.db.pool().begin().await.unwrap();
        self.access.revoke(&mut tx, tuple).await.unwrap();
        tx.commit().await.unwrap();
    }

    async fn sees(&self, user: Uuid, item: Uuid) -> bool {
        self.access
            .permissions()
            .check(self.db.pool(), user, item, access::Perms::VIEW)
            .await
            .unwrap()
    }

    async fn via_goal(&self, actor: Uuid, item: Uuid) -> Vec<(Uuid, bool)> {
        self.items
            .members(actor, item, |_| async { Ok(HashMap::new()) })
            .await
            .unwrap()
            .members
            .into_iter()
            .map(|m| (m.user_id, m.via_goal))
            .collect()
    }

    async fn preview(&self, actor: Uuid, goal: Uuid, item: Uuid) -> Vec<(Uuid, Vec<Uuid>)> {
        let mut conn = self.db.pool().acquire().await.unwrap();
        self.access
            .permissions()
            .preview_goal_link(&mut conn, actor, goal, item)
            .await
            .unwrap()
            .unwrap()
            .into_iter()
            .map(|p| (p.item_id, p.new_viewers))
            .collect()
    }
}

#[tokio::test]
async fn d8_k1_d9_the_goal_s_members_watch_the_owner_s_item_through_the_goal() {
    let w = World::new().await;
    let goal = w.goal().await.item.id;
    w.grant(RelationTuple::new(goal, Relation::Assignee, w.ayse))
        .await;
    let task = w.item(w.ali, "task").await;
    // V7: Ali is told first that Ayşe will see the task.
    assert_eq!(
        w.preview(w.ali, goal, task).await,
        vec![(task, vec![w.ayse])]
    );
    w.goals.link(w.ali, goal, task).await.unwrap();
    assert!(w.sees(w.ayse, task).await);
    assert_eq!(
        w.via_goal(w.ali, task).await,
        vec![(w.ali, false), (w.ayse, true)]
    );
    // While she is on the goal nobody removes her from the task, nor can she leave it.
    for actor in [w.ali, w.ayse] {
        assert!(matches!(
            w.items.remove_member(actor, task, w.ayse).await,
            Err(AppError::Validation(_))
        ));
    }
    // Someone who joins the goal joins the task too; leaving the goal ends it.
    let cem = Uuid::now_v7();
    w.grant(RelationTuple::new(goal, Relation::Watcher, cem))
        .await;
    assert!(w.sees(cem, task).await);
    w.revoke(RelationTuple::new(goal, Relation::Watcher, cem))
        .await;
    assert!(!w.sees(cem, task).await);
    // A direct membership outlives the goal's; once direct she may leave, the goal's stays.
    w.grant(RelationTuple::new(task, Relation::Watcher, w.ayse))
        .await;
    assert_eq!(
        w.via_goal(w.ali, task).await,
        vec![(w.ali, false), (w.ayse, false)]
    );
    w.goals.unlink(w.ali, goal, task).await.unwrap();
    assert!(w.sees(w.ayse, task).await);
    w.goals.link(w.ali, goal, task).await.unwrap();
    w.items.remove_member(w.ayse, task, w.ayse).await.unwrap();
    assert!(w.sees(w.ayse, task).await, "still on the goal");
    // Unlinking drops what came through the goal.
    w.goals.unlink(w.ali, goal, task).await.unwrap();
    assert!(!w.sees(w.ayse, task).await);
    assert_eq!(w.via_goal(w.ali, task).await, vec![(w.ali, false)]);
}

#[tokio::test]
async fn d8_k2_an_item_with_the_goal_s_members_links_without_owning_it() {
    let w = World::new().await;
    let goal = w.goal().await.item.id;
    w.grant(RelationTuple::new(goal, Relation::Watcher, w.ayse))
        .await;
    // Ayşe's task, shared with Ali as a watcher: the beta bug (GB-54) now links.
    let hers = w.item(w.ayse, "task").await;
    w.grant(RelationTuple::new(hers, Relation::Watcher, w.ali))
        .await;
    assert!(w.preview(w.ali, goal, hers).await.is_empty());
    let linked = w.goals.link(w.ali, goal, hers).await.unwrap();
    assert_eq!(kinds(&linked), vec![("task", true)]);
    // Linking twice changes nothing; nobody watches it through the goal.
    w.goals.link(w.ali, goal, hers).await.unwrap();
    assert_eq!(
        w.via_goal(w.ayse, hers).await,
        vec![(w.ayse, false), (w.ali, false)]
    );
    // V9 (D10 pending): Cem joins the goal but does not see Ayşe's task, nor its link.
    let cem = Uuid::now_v7();
    w.grant(RelationTuple::new(goal, Relation::Watcher, cem))
        .await;
    assert!(!w.sees(cem, hers).await);
    assert!(w.goals.goal(cem, goal).await.unwrap().links.is_empty());
    // Ali may still unlink it, with sight of it alone.
    w.goals.unlink(w.ali, goal, hers).await.unwrap();
    assert!(w.goals.goal(w.ali, goal).await.unwrap().links.is_empty());
}

#[tokio::test]
async fn d8_k3_an_assignee_links_an_unshared_item_of_their_own() {
    let w = World::new().await;
    let goal = w.goal().await.item.id;
    w.grant(RelationTuple::new(goal, Relation::Assignee, w.ayse))
        .await;
    let hers = w.item(w.ayse, "routine").await;
    assert_eq!(
        w.preview(w.ayse, goal, hers).await,
        vec![(hers, vec![w.ali])]
    );
    w.goals.link(w.ayse, goal, hers).await.unwrap();
    assert!(w.sees(w.ali, hers).await);
    assert_eq!(
        w.via_goal(w.ayse, hers).await,
        vec![(w.ayse, false), (w.ali, true)]
    );
    // Ali cannot remove himself from it while on the goal, nor can its owner remove him.
    assert!(matches!(
        w.items.remove_member(w.ayse, hers, w.ali).await,
        Err(AppError::Validation(_))
    ));
    // Ayşe leaving the goal ends her link's sharing but not her ownership.
    w.revoke(RelationTuple::new(goal, Relation::Assignee, w.ayse))
        .await;
    assert!(w.sees(w.ayse, hers).await);
}

#[tokio::test]
async fn d8_refusals_name_the_reason() {
    use kernel::FieldErrorCode;
    let w = World::new().await;
    let goal = w.goal().await.item.id;
    w.grant(RelationTuple::new(goal, Relation::Assignee, w.ayse))
        .await;
    let cem = Uuid::now_v7();
    // Someone outside the goal sees Ali's task.
    let shared = w.item(w.ali, "task").await;
    w.grant(RelationTuple::new(shared, Relation::Watcher, cem))
        .await;
    assert_eq!(
        refusal(w.goals.link(w.ali, goal, shared).await),
        FieldErrorCode::OutsideGoal
    );
    // Ali's task shared with Ayşe only, which Ayşe (an assignee, not its owner) tries to link:
    // Ayşe and Ali are the goal's members, so this is K2 and allowed.
    let theirs = w.item(w.ali, "task").await;
    w.grant(RelationTuple::new(theirs, Relation::Watcher, w.ayse))
        .await;
    w.goals.link(w.ayse, goal, theirs).await.unwrap();
    // Add Cem to the goal: Ayşe's own task shared with Ali alone is no longer the goal's members,
    // and Ayşe does not own the goal.
    w.grant(RelationTuple::new(goal, Relation::Watcher, cem))
        .await;
    let hers = w.item(w.ayse, "task").await;
    w.grant(RelationTuple::new(hers, Relation::Watcher, w.ali))
        .await;
    assert_eq!(
        refusal(w.goals.link(w.ayse, goal, hers).await),
        FieldErrorCode::MembersDiffer
    );
    // The preview refuses the same way, and nothing was linked.
    let mut conn = w.db.pool().acquire().await.unwrap();
    assert_eq!(
        w.access
            .permissions()
            .preview_goal_link(&mut conn, w.ayse, goal, hers)
            .await
            .unwrap(),
        Err(access::GoalLinkRefusal::MembersDiffer)
    );
    assert!(!w.sees(cem, hers).await);
    // A task cannot be linked to a goal around these rules.
    assert!(matches!(
        w.items.link(w.ali, shared, goal).await,
        Err(AppError::Validation(_))
    ));
}

#[tokio::test]
async fn d9_deleting_the_goal_or_the_item_ends_what_came_through_it() {
    let w = World::new().await;
    let goal = w.goal().await.item.id;
    w.grant(RelationTuple::new(goal, Relation::Watcher, w.ayse))
        .await;
    let task = w.item(w.ali, "task").await;
    w.goals.link(w.ali, goal, task).await.unwrap();
    assert!(w.sees(w.ayse, task).await);
    let mut tx = w.db.pool().begin().await.unwrap();
    w.access.remove_item(&mut tx, goal).await.unwrap();
    tx.commit().await.unwrap();
    assert!(!w.sees(w.ayse, task).await);
    assert!(w.sees(w.ali, task).await);
}

// --- D10: pending access for people who join after a K2 link (T7.7.24) ---

async fn requests(w: &World, event: &str) -> Vec<serde_json::Value> {
    sqlx::query_scalar("SELECT payload FROM outbox WHERE event_type = $1 ORDER BY id")
        .bind(event)
        .fetch_all(w.db.pool())
        .await
        .unwrap()
}

#[tokio::test]
async fn d10_a_late_member_waits_for_the_owner_and_sees_nothing_of_the_item() {
    let w = World::new().await;
    let goal = w.goal().await.item.id;
    w.grant(RelationTuple::new(goal, Relation::Watcher, w.ayse))
        .await;
    // Ayşe's task, shared with Ali, linked under K2.
    let hers = w.item(w.ayse, "task").await;
    w.grant(RelationTuple::new(hers, Relation::Watcher, w.ali))
        .await;
    w.goals.link(w.ali, goal, hers).await.unwrap();
    w.fixed.set(hers, 0.5, 1.0, 1.0);
    // Ali adds Cem to the goal; Cem cannot see Ayşe's task, so Ayşe is asked.
    let cem = Uuid::now_v7();
    w.grant(RelationTuple::new(goal, Relation::Watcher, cem))
        .await;
    w.goals.request_access(goal, cem, w.ali).await.unwrap();
    w.goals.request_access(goal, cem, w.ali).await.unwrap();
    let asked = requests(&w, "goal.access_requested").await;
    assert_eq!(asked.len(), 1, "asked once");
    assert_eq!(asked[0]["owner_id"], serde_json::json!(w.ayse));
    let id: Uuid = serde_json::from_value(asked[0]["request_id"].clone()).unwrap();

    // V9: Cem sees the goal and its total, never the task, its id or its title.
    let seen = w.goals.goal(cem, goal).await.unwrap();
    assert!(seen.links.is_empty());
    assert!(seen.pending_access.is_empty());
    let text = serde_json::to_string(&seen).unwrap();
    assert!(!text.contains(&hers.to_string()) && !text.contains("a task"));
    assert!(matches!(
        w.goals.access_request(cem, id).await,
        Err(AppError::NotFound)
    ));
    // The others see who waits for which item.
    let pending = w.goals.goal(w.ali, goal).await.unwrap().pending_access;
    assert_eq!(pending.len(), 1);
    assert_eq!((pending[0].user_id, pending[0].item_id), (cem, hers));

    // Only the owner answers; Ali (who sees the task) cannot.
    assert!(matches!(
        w.goals.answer_access_request(w.ali, id, true).await,
        Err(AppError::NotFound)
    ));
    w.goals
        .answer_access_request(w.ayse, id, true)
        .await
        .unwrap();
    assert!(w.sees(cem, hers).await);
    assert!(
        w.goals
            .goal(w.ali, goal)
            .await
            .unwrap()
            .pending_access
            .is_empty()
    );
    assert!(matches!(
        w.goals.answer_access_request(w.ayse, id, false).await,
        Err(AppError::Conflict(_))
    ));
    let answered = requests(&w, "goal.access_answered").await;
    assert_eq!(answered[0]["accepted"], serde_json::json!(true));
}

#[tokio::test]
async fn d10_a_refusal_keeps_the_item_hidden_and_tells_who_added_them() {
    let w = World::new().await;
    let goal = w.goal().await.item.id;
    w.grant(RelationTuple::new(goal, Relation::Watcher, w.ayse))
        .await;
    let hers = w.item(w.ayse, "task").await;
    w.grant(RelationTuple::new(hers, Relation::Watcher, w.ali))
        .await;
    w.goals.link(w.ali, goal, hers).await.unwrap();
    // Ali's own task is shared with the goal (K1): a new member sees it at once, nobody is asked.
    let his = w.item(w.ali, "task").await;
    w.goals.link(w.ali, goal, his).await.unwrap();
    let cem = Uuid::now_v7();
    w.grant(RelationTuple::new(goal, Relation::Watcher, cem))
        .await;
    w.goals.request_access(goal, cem, w.ali).await.unwrap();
    assert!(w.sees(cem, his).await);
    let asked = requests(&w, "goal.access_requested").await;
    assert_eq!(asked.len(), 1);
    let id: Uuid = serde_json::from_value(asked[0]["request_id"].clone()).unwrap();
    w.goals
        .answer_access_request(w.ayse, id, false)
        .await
        .unwrap();
    assert!(!w.sees(cem, hers).await);
    let answered = requests(&w, "goal.access_answered").await;
    assert_eq!(answered[0]["accepted"], serde_json::json!(false));
    assert_eq!(answered[0]["requested_by"], serde_json::json!(w.ali));
    // Nobody waits any more; leaving the goal also ends a pending request's listing.
    assert!(
        w.goals
            .goal(w.ali, goal)
            .await
            .unwrap()
            .pending_access
            .is_empty()
    );
    let dan = Uuid::now_v7();
    w.grant(RelationTuple::new(goal, Relation::Watcher, dan))
        .await;
    w.goals.request_access(goal, dan, w.ali).await.unwrap();
    assert_eq!(
        w.goals
            .goal(w.ali, goal)
            .await
            .unwrap()
            .pending_access
            .len(),
        1
    );
    w.revoke(RelationTuple::new(goal, Relation::Watcher, dan))
        .await;
    assert!(
        w.goals
            .goal(w.ali, goal)
            .await
            .unwrap()
            .pending_access
            .is_empty()
    );
}

struct Everyone;

impl items::SharingPolicy for Everyone {
    fn can_share(&self, _from: Uuid, _to: Uuid) -> items::SharingFuture<'_> {
        Box::pin(async { Ok(true) })
    }
}

#[tokio::test]
async fn d10_accepting_a_goal_invitation_asks_the_owners_through_the_outbox() {
    let w = World::new().await;
    let goal = w.goal().await.item.id;
    w.grant(RelationTuple::new(goal, Relation::Watcher, w.ayse))
        .await;
    let hers = w.item(w.ayse, "task").await;
    w.grant(RelationTuple::new(hers, Relation::Watcher, w.ali))
        .await;
    w.goals.link(w.ali, goal, hers).await.unwrap();
    let mut dispatcher = db::outbox::Dispatcher::new(db::outbox::DispatchConfig::default());
    goals::register(&mut dispatcher, w.goals.clone());
    // Ali invites Cem to the goal; Cem accepts.
    let sharing = w.items.clone().with_sharing(Arc::new(Everyone));
    let cem = Uuid::now_v7();
    let invitation = sharing
        .invite(
            w.ali,
            goal,
            items::CreateInvitationRequest {
                to_user: cem,
                role: items::InvitationRole::Watcher,
            },
        )
        .await
        .unwrap();
    sharing.accept_invitation(cem, invitation.id).await.unwrap();
    dispatcher.dispatch_batch(w.db.pool()).await.unwrap();
    let asked = requests(&w, "goal.access_requested").await;
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0]["user_id"], serde_json::json!(cem));
}

#[tokio::test]
async fn d10_nothing_is_asked_without_a_goal_or_an_inviter_who_sees_it() {
    let w = World::new().await;
    let task = w.item(w.ali, "task").await;
    // Not a goal.
    w.goals.request_access(task, w.ayse, w.ali).await.unwrap();
    // An inviter who no longer sees the goal asks nothing in their name.
    let goal = w.goal().await.item.id;
    w.goals
        .request_access(goal, w.ayse, Uuid::now_v7())
        .await
        .unwrap();
    // The member's own item needs nobody's approval.
    let hers = w.item(w.ayse, "task").await;
    w.grant(RelationTuple::new(hers, Relation::Watcher, w.ali))
        .await;
    w.grant(RelationTuple::new(goal, Relation::Watcher, w.ayse))
        .await;
    w.goals.link(w.ali, goal, hers).await.unwrap();
    w.revoke(RelationTuple::new(hers, Relation::Owner, w.ayse))
        .await;
    w.goals.request_access(goal, w.ayse, w.ali).await.unwrap();
    assert!(requests(&w, "goal.access_requested").await.is_empty());
}
