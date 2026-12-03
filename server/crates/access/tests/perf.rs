//! Access computation and recompute at team scale (T5.2.4, ARCHITECTURE §6.4, §18): a team of
//! `ACCESS_PERF_MEMBERS` people (1000) owning `ACCESS_PERF_ITEMS` items (50 000).
//!
//! Measures only with `ACCESS_PERF=1` and a release build (the "Access performance" CI job,
//! server/README.md, "Erişim performansı"). Every measurement is printed as `access-perf <name> <ms> ms (limit <ms>
//! ms)` and, over its limit, as a GitHub Actions `::warning::`: limits warn, they never fail the
//! build. The database part uses `ACCESS_PERF_DB_ITEMS` items (2 000) because the access cache of
//! a whole 50 000-item team is about 40 million rows; its cost grows linearly with the rows.
//!
//! Without `ACCESS_PERF` (plain `cargo test`) the same steps run on a small team and only their
//! results are asserted, so the measurement code keeps compiling and working.

// Integration-test file: panics are the failure mechanism, including in helpers. The measurements
// are printed: that output is what the CI job reports.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::print_stdout)]

use std::collections::HashMap;
use std::fmt::Write as _;
use std::time::{Duration, Instant};

use access::{
    AccessConfig, AccessContext, AccessEngine, AccessGraph, Change, ItemAttrs, Relation as R,
    RelationTuple, RolePolicy, TeamVisibility, affected_items, compute_access,
};
use db::PgPool;
use db::testing::TestDb;
use sqlx::PgConnection;
use uuid::Uuid;

fn measuring() -> bool {
    std::env::var("ACCESS_PERF").is_ok_and(|v| v == "1")
}

/// `name` from the environment when measuring, else `default` when measuring and `small` in a
/// plain test run.
fn scale(name: &str, default: usize, small: usize) -> usize {
    if !measuring() {
        return small;
    }
    std::env::var(name)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

/// Writes one measurement; warns (never fails) when it is over `limit`.
fn report(name: &str, took: Duration, limit: Duration) {
    if !measuring() {
        return;
    }
    let ms = took.as_millis();
    let limit_ms = limit.as_millis();
    println!("access-perf {name} {ms} ms (limit {limit_ms} ms)");
    if took > limit {
        println!("::warning title=Access performance::{name} took {ms} ms, limit {limit_ms} ms");
    }
    if let Ok(path) = std::env::var("GITHUB_STEP_SUMMARY") {
        let mut line = String::new();
        let mark = if took > limit { "⚠️" } else { "✅" };
        let _ = writeln!(line, "| {mark} `{name}` | {ms} ms | {limit_ms} ms |");
        let _ = std::fs::OpenOptions::new()
            .append(true)
            .create(true)
            .open(path)
            .and_then(|mut f| std::io::Write::write_all(&mut f, line.as_bytes()));
    }
}

fn ms(value: u64) -> Duration {
    Duration::from_millis(value)
}

/// A team: one admin, 2% managers, 8% guests, the rest members. Four in five items are visible
/// to the whole team (V12); the others to their creator and two assignees.
struct Team {
    id: Uuid,
    members: Vec<(Uuid, R)>,
    items: Vec<Uuid>,
    attrs: HashMap<Uuid, ItemAttrs>,
    assignees: Vec<(Uuid, Uuid)>,
}

impl Team {
    fn new(members: usize, items: usize) -> Self {
        let id = Uuid::now_v7();
        let members: Vec<(Uuid, R)> = (0..members)
            .map(|i| {
                let role = match i {
                    0 => R::TeamAdmin,
                    _ if i % 50 == 1 => R::TeamManager,
                    _ if i % 12 == 2 => R::TeamGuest,
                    _ => R::TeamMember,
                };
                (Uuid::now_v7(), role)
            })
            .collect();
        let items: Vec<Uuid> = (0..items).map(|_| Uuid::now_v7()).collect();
        let mut attrs = HashMap::new();
        let mut assignees = Vec::new();
        for (i, item) in items.iter().enumerate() {
            let creator = members[i % members.len()].0;
            let visibility = if i % 5 == 0 {
                assignees.push((*item, members[(i + 1) % members.len()].0));
                assignees.push((*item, members[(i + 2) % members.len()].0));
                TeamVisibility::Assignees
            } else {
                TeamVisibility::All
            };
            attrs.insert(
                *item,
                ItemAttrs {
                    team_visibility: visibility,
                    created_by: Some(creator),
                    ..ItemAttrs::default()
                },
            );
        }
        Self {
            id,
            members,
            items,
            attrs,
            assignees,
        }
    }

    fn tuples(&self) -> impl Iterator<Item = RelationTuple> + '_ {
        let roles = self
            .members
            .iter()
            .map(|(user, role)| RelationTuple::new(self.id, *role, *user));
        let owned = self
            .items
            .iter()
            .map(|item| RelationTuple::new(*item, R::OwnedBy, self.id));
        let assigned = self
            .assignees
            .iter()
            .map(|(item, user)| RelationTuple::new(*item, R::Assignee, *user));
        roles.chain(owned).chain(assigned)
    }

    fn graph(&self) -> AccessGraph {
        let mut graph: AccessGraph = self.tuples().collect();
        for (item, attrs) in &self.attrs {
            graph.set_item(*item, *attrs);
        }
        graph.set_team_policy(self.id, RolePolicy::default());
        graph
    }
}

#[test]
fn pure_access_computation_at_team_scale() {
    let members = scale("ACCESS_PERF_MEMBERS", 1000, 40);
    let items = scale("ACCESS_PERF_ITEMS", 50_000, 300);
    let team = Team::new(members, items);

    let started = Instant::now();
    let graph = team.graph();
    report("graph_build", started.elapsed(), ms(2_000));

    // One item, as a permission check or a "why am I seeing this?" (V11) computes it.
    let started = Instant::now();
    let one = compute_access(&graph, team.items[1]);
    report("compute_one_item", started.elapsed(), ms(50));
    assert_eq!(one.len(), members);

    // Who is affected when someone joins the team: every team item (§6.4 step 1).
    let joining = RelationTuple::new(team.id, R::TeamMember, Uuid::now_v7());
    let started = Instant::now();
    let affected = affected_items(&graph, &Change::Relation(joining));
    report("affected_by_member_change", started.elapsed(), ms(500));
    assert_eq!(affected.len(), items);

    // All items: the computation an expansion job runs before writing.
    let started = Instant::now();
    let mut rows = 0usize;
    for item in &team.items {
        rows += compute_access(&graph, *item).len();
    }
    report("compute_all_items", started.elapsed(), ms(10_000));
    println!("access-perf rows_computed {rows}");
    assert!(rows >= items);
}

/// Item attributes from the fixture, as the `items` module would give them.
struct Attrs(HashMap<Uuid, ItemAttrs>);

impl AccessContext for Attrs {
    async fn item_attrs(
        &self,
        _conn: &mut PgConnection,
        items: &[Uuid],
    ) -> sqlx::Result<HashMap<Uuid, ItemAttrs>> {
        Ok(items
            .iter()
            .filter_map(|i| self.0.get(i).map(|a| (*i, *a)))
            .collect())
    }

    async fn team_policies(
        &self,
        _conn: &mut PgConnection,
        _teams: &[Uuid],
    ) -> sqlx::Result<HashMap<Uuid, RolePolicy>> {
        Ok(HashMap::new())
    }
}

/// Stores the relations in one statement per kind, bypassing the engine (setup only).
async fn seed(pool: &PgPool, team: &Team) {
    let tuples: Vec<RelationTuple> = team.tuples().collect();
    for chunk in tuples.chunks(10_000) {
        let object_types: Vec<&str> = chunk.iter().map(|t| t.object_type().as_str()).collect();
        let objects: Vec<Uuid> = chunk.iter().map(|t| t.object_id()).collect();
        let relations: Vec<&str> = chunk.iter().map(|t| t.relation().as_str()).collect();
        let subject_types: Vec<&str> = chunk.iter().map(|t| t.subject_type().as_str()).collect();
        let subjects: Vec<Uuid> = chunk.iter().map(|t| t.subject_id()).collect();
        sqlx::query(
            "INSERT INTO access_relations (object_type, object_id, relation, subject_type, subject_id)
             SELECT * FROM unnest($1::text[], $2::uuid[], $3::text[], $4::text[], $5::uuid[])",
        )
        .bind(&object_types)
        .bind(&objects)
        .bind(&relations)
        .bind(&subject_types)
        .bind(&subjects)
        .execute(pool)
        .await
        .unwrap();
    }
}

async fn cached_rows(pool: &PgPool) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM item_access")
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn commit<F>(pool: &PgPool, f: F) -> Duration
where
    F: AsyncFnOnce(&mut PgConnection),
{
    let started = Instant::now();
    let mut tx = pool.begin().await.unwrap();
    f(&mut tx).await;
    tx.commit().await.unwrap();
    started.elapsed()
}

#[tokio::test]
async fn recompute_at_team_scale() {
    let members = scale("ACCESS_PERF_MEMBERS", 1000, 40);
    let items = scale("ACCESS_PERF_DB_ITEMS", 2_000, 600);
    let team = Team::new(members, items);
    let db = TestDb::new().await;
    let pool = db.pool().clone();
    seed(&pool, &team).await;
    let ctx = || Attrs(team.attrs.clone());

    // The whole team's cache from nothing, in one transaction: the worst case of a role matrix
    // change (T5.1.2).
    let unlimited = AccessEngine::new(
        ctx(),
        AccessConfig {
            sync_limit: usize::MAX,
        },
    );
    let full = commit(&pool, async |tx| {
        let done = unlimited
            .recompute(tx, Change::Team(team.id))
            .await
            .unwrap();
        assert_eq!(done.affected.len(), items);
    })
    .await;
    let rows = cached_rows(&pool).await;
    println!("access-perf db_rows {rows}");
    report("db_full_team_recompute", full, ms(15_000));
    let per_million = full.as_secs_f64() * 1_000_000.0 / rows as f64;
    println!("access-perf db_seconds_per_million_rows {per_million:.1}");

    // Someone joins (§6.4 step 3): the request only enqueues; the job widens.
    let engine = AccessEngine::new(ctx(), AccessConfig::default());
    let mut worker = jobs::Worker::new(jobs::WorkerConfig::default());
    engine.register(&mut worker, pool.clone());
    let joining = Uuid::now_v7();
    let request = commit(&pool, async |tx| {
        let tuple = RelationTuple::new(team.id, R::TeamMember, joining);
        assert!(engine.grant(tx, tuple).await.unwrap());
    })
    .await;
    report("db_member_join_request", request, ms(1_000));
    let started = Instant::now();
    let outcome = worker.run_batch(&pool).await.unwrap();
    assert_eq!((outcome.failed, outcome.retried), (0, 0), "{outcome:?}");
    report("db_member_join_expansion", started.elapsed(), ms(2_000));

    // Someone leaves: removal is always synchronous (§6.4 step 3), in the request.
    let leaving = commit(&pool, async |tx| {
        let tuple = RelationTuple::new(team.id, R::TeamMember, joining);
        assert!(engine.revoke(tx, tuple).await.unwrap());
    })
    .await;
    report("db_member_leave_request", leaving, ms(1_000));

    // One permission check, as every request makes it.
    let permissions = engine.permissions();
    let started = Instant::now();
    let user = team.members[3].0;
    for item in team.items.iter().take(100) {
        let _ = permissions
            .check(&pool, user, *item, access::Perms::VIEW)
            .await
            .unwrap();
    }
    report("db_check_x100", started.elapsed(), ms(500));
}
