//! Synchronous recompute of `item_access` for every V8 trigger (T1.1.3, ARCHITECTURE §6.4)
//! against a real Postgres 17. Requires Docker (or `TEST_DATABASE_URL`).

// Integration-test file: panics are the failure mechanism, including in helpers.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::{BTreeMap, HashMap};
use std::sync::Mutex;

use access::{
    AccessConfig, AccessContext, AccessEngine, Change, DefaultAccessContext, ItemAttrs,
    Relation as R, RelationTuple, RolePolicy, TeamVisibility,
};
use db::PgPool;
use db::testing::TestDb;
use sqlx::PgConnection;
use uuid::Uuid;

const VIEW: i32 = 1;
const VE: i32 = 3;
const ALL: i32 = 63;

fn id() -> Uuid {
    Uuid::now_v7()
}

fn t(object: Uuid, relation: R, subject: Uuid) -> RelationTuple {
    RelationTuple::new(object, relation, subject)
}

/// `item_access` rows of `item`: user -> perms bits.
async fn access_of(pool: &PgPool, item: Uuid) -> BTreeMap<Uuid, i32> {
    sqlx::query_as::<_, (Uuid, i32)>("SELECT user_id, perms FROM item_access WHERE item_id = $1")
        .bind(item)
        .fetch_all(pool)
        .await
        .unwrap()
        .into_iter()
        .collect()
}

async fn reasons_of(pool: &PgPool, item: Uuid, user: Uuid) -> serde_json::Value {
    sqlx::query_scalar("SELECT reasons FROM item_access WHERE item_id = $1 AND user_id = $2")
        .bind(item)
        .bind(user)
        .fetch_one(pool)
        .await
        .unwrap()
}

/// Commits a grant in its own transaction.
async fn granted(pool: &PgPool, tuple: RelationTuple, engine: &AccessEngine<impl AccessContext>) {
    let mut tx = pool.begin().await.unwrap();
    assert!(engine.grant(&mut tx, tuple).await.unwrap());
    tx.commit().await.unwrap();
}

async fn revoked(pool: &PgPool, tuple: RelationTuple, engine: &AccessEngine<impl AccessContext>) {
    let mut tx = pool.begin().await.unwrap();
    assert!(engine.revoke(&mut tx, tuple).await.unwrap());
    tx.commit().await.unwrap();
}

/// Item attributes and team policies the test controls, standing in for `items` and `teams`.
#[derive(Default)]
struct TestContext {
    attrs: Mutex<HashMap<Uuid, ItemAttrs>>,
    policies: Mutex<HashMap<Uuid, RolePolicy>>,
}

impl AccessContext for TestContext {
    async fn item_attrs(
        &self,
        _conn: &mut PgConnection,
        items: &[Uuid],
    ) -> sqlx::Result<HashMap<Uuid, ItemAttrs>> {
        let attrs = self.attrs.lock().unwrap();
        Ok(items
            .iter()
            .filter_map(|i| attrs.get(i).map(|a| (*i, *a)))
            .collect())
    }

    async fn team_policies(
        &self,
        _conn: &mut PgConnection,
        teams: &[Uuid],
    ) -> sqlx::Result<HashMap<Uuid, RolePolicy>> {
        let policies = self.policies.lock().unwrap();
        Ok(teams
            .iter()
            .filter_map(|t| policies.get(t).map(|p| (*t, *p)))
            .collect())
    }
}

fn engine() -> AccessEngine<DefaultAccessContext> {
    AccessEngine::new(DefaultAccessContext, AccessConfig::default())
}

#[tokio::test]
async fn linking_and_unlinking_a_page() {
    let db = TestDb::new().await;
    let (ali, ayse, page, task) = (id(), id(), id(), id());
    granted(db.pool(), t(page, R::Owner, ali), &engine()).await;
    granted(db.pool(), t(task, R::Owner, ayse), &engine()).await;
    assert_eq!(
        access_of(db.pool(), page).await,
        BTreeMap::from([(ali, ALL)])
    );

    granted(db.pool(), t(page, R::LinkedTo, task), &engine()).await;
    assert_eq!(
        access_of(db.pool(), page).await,
        BTreeMap::from([(ali, ALL), (ayse, VE)])
    );
    assert_eq!(
        reasons_of(db.pool(), page, ayse).await,
        serde_json::json!([{ "kind": "linked", "item_id": task }])
    );

    // V8: access that came through the link drops with it.
    revoked(db.pool(), t(page, R::LinkedTo, task), &engine()).await;
    assert_eq!(
        access_of(db.pool(), page).await,
        BTreeMap::from([(ali, ALL)])
    );
}

#[tokio::test]
async fn adding_and_removing_a_member_reaches_linked_pages() {
    let db = TestDb::new().await;
    let (ali, can, page, page2, task) = (id(), id(), id(), id(), id());
    for tuple in [
        t(task, R::Owner, ali),
        t(page, R::Owner, ali),
        t(page, R::LinkedTo, task),
        t(page2, R::Owner, ali),
        t(page2, R::LinkedTo, page),
    ] {
        granted(db.pool(), tuple, &engine()).await;
    }

    let mut tx = db.pool().begin().await.unwrap();
    assert!(
        engine()
            .grant(&mut tx, t(task, R::Assignee, can))
            .await
            .unwrap()
    );
    tx.commit().await.unwrap();
    assert_eq!(access_of(db.pool(), task).await[&can], VE);
    assert_eq!(access_of(db.pool(), page).await[&can], VE);
    assert_eq!(access_of(db.pool(), page2).await[&can], VE);

    revoked(db.pool(), t(task, R::Assignee, can), &engine()).await;
    for item in [task, page, page2] {
        assert!(!access_of(db.pool(), item).await.contains_key(&can));
    }
}

#[tokio::test]
async fn notebook_membership_change() {
    let db = TestDb::new().await;
    let (ali, ayse, notebook, page) = (id(), id(), id(), id());
    granted(db.pool(), t(notebook, R::Owner, ali), &engine()).await;
    granted(db.pool(), t(page, R::Owner, ali), &engine()).await;
    granted(db.pool(), t(page, R::InNotebook, notebook), &engine()).await;

    granted(db.pool(), t(notebook, R::Viewer, ayse), &engine()).await;
    assert_eq!(access_of(db.pool(), notebook).await[&ayse], VIEW);
    assert_eq!(access_of(db.pool(), page).await[&ayse], VIEW);

    revoked(db.pool(), t(notebook, R::Viewer, ayse), &engine()).await;
    assert!(!access_of(db.pool(), page).await.contains_key(&ayse));
}

#[tokio::test]
async fn team_role_change() {
    let db = TestDb::new().await;
    let engine = AccessEngine::new(TestContext::default(), AccessConfig::default());
    let ctx = engine.context();
    let (ali, ayse, team, task, page) = (id(), id(), id(), id(), id());
    ctx.attrs.lock().unwrap().insert(
        task,
        ItemAttrs {
            team_visibility: TeamVisibility::Assignees,
            created_by: Some(ali),
            ..ItemAttrs::default()
        },
    );
    granted(db.pool(), t(team, R::TeamAdmin, ali), &engine).await;
    granted(db.pool(), t(team, R::TeamMember, ayse), &engine).await;
    granted(db.pool(), t(task, R::OwnedBy, team), &engine).await;
    granted(db.pool(), t(page, R::Owner, ali), &engine).await;
    granted(db.pool(), t(page, R::LinkedTo, task), &engine).await;
    // Assignee-only team task: the member does not see it, nor the page linked to it.
    assert_eq!(
        access_of(db.pool(), task).await,
        BTreeMap::from([(ali, ALL)])
    );
    assert!(!access_of(db.pool(), page).await.contains_key(&ayse));

    // Promotion to manager: managers see every team item (V12), and the linked page follows.
    let mut tx = db.pool().begin().await.unwrap();
    engine
        .grant(&mut tx, t(team, R::TeamManager, ayse))
        .await
        .unwrap();
    let affected = engine
        .recompute(&mut tx, Change::Relation(t(team, R::TeamManager, ayse)))
        .await
        .unwrap()
        .affected;
    tx.commit().await.unwrap();
    let mut expected = vec![task, page];
    expected.sort();
    assert_eq!(affected, expected);
    assert_eq!(access_of(db.pool(), task).await[&ayse], 31);
    assert_eq!(access_of(db.pool(), page).await[&ayse], VE);

    revoked(db.pool(), t(team, R::TeamManager, ayse), &engine).await;
    assert!(!access_of(db.pool(), task).await.contains_key(&ayse));
    assert!(!access_of(db.pool(), page).await.contains_key(&ayse));
}

#[tokio::test]
async fn visibility_mode_and_role_matrix_changes() {
    let db = TestDb::new().await;
    let engine = AccessEngine::new(TestContext::default(), AccessConfig::default());
    let ctx = engine.context();
    let (ali, ayse, team, task) = (id(), id(), id(), id());
    granted(db.pool(), t(team, R::TeamAdmin, ali), &engine).await;
    granted(db.pool(), t(team, R::TeamGuest, ayse), &engine).await;
    granted(db.pool(), t(task, R::OwnedBy, team), &engine).await;
    assert_eq!(access_of(db.pool(), task).await[&ayse], VIEW);

    // V12: switching to "assignees only" removes the guest.
    ctx.attrs.lock().unwrap().insert(
        task,
        ItemAttrs {
            team_visibility: TeamVisibility::Assignees,
            created_by: Some(ali),
            ..ItemAttrs::default()
        },
    );
    let mut tx = db.pool().begin().await.unwrap();
    assert_eq!(
        engine
            .recompute(&mut tx, Change::Item(task))
            .await
            .unwrap()
            .affected,
        [task]
    );
    tx.commit().await.unwrap();
    assert_eq!(
        access_of(db.pool(), task).await,
        BTreeMap::from([(ali, ALL)])
    );

    // Back to "all team", then the admin lets guests edit (TK3).
    ctx.attrs.lock().unwrap().clear();
    ctx.policies.lock().unwrap().insert(
        team,
        RolePolicy {
            guest: access::Perms::VIEW | access::Perms::EDIT,
            ..RolePolicy::default()
        },
    );
    let mut tx = db.pool().begin().await.unwrap();
    assert_eq!(
        engine
            .recompute(&mut tx, Change::Team(team))
            .await
            .unwrap()
            .affected,
        [task]
    );
    tx.commit().await.unwrap();
    assert_eq!(access_of(db.pool(), task).await[&ayse], VE);
}

#[tokio::test]
async fn recompute_is_part_of_the_callers_transaction() {
    let db = TestDb::new().await;
    let (ali, ayse, task) = (id(), id(), id());
    granted(db.pool(), t(task, R::Owner, ali), &engine()).await;

    // Rolled back: neither the relation nor the access survives.
    let mut tx = db.pool().begin().await.unwrap();
    engine()
        .grant(&mut tx, t(task, R::Watcher, ayse))
        .await
        .unwrap();
    let inside: Option<i32> =
        sqlx::query_scalar("SELECT perms FROM item_access WHERE item_id = $1 AND user_id = $2")
            .bind(task)
            .bind(ayse)
            .fetch_optional(&mut *tx)
            .await
            .unwrap();
    assert_eq!(inside, Some(VIEW), "visible inside the transaction");
    tx.rollback().await.unwrap();
    assert_eq!(
        access_of(db.pool(), task).await,
        BTreeMap::from([(ali, ALL)])
    );
}

#[tokio::test]
async fn repeated_grants_and_missing_revokes_are_no_ops() {
    let db = TestDb::new().await;
    let (ali, task) = (id(), id());
    let mut tx = db.pool().begin().await.unwrap();
    assert!(
        engine()
            .grant(&mut tx, t(task, R::Owner, ali))
            .await
            .unwrap()
    );
    assert!(
        !engine()
            .grant(&mut tx, t(task, R::Owner, ali))
            .await
            .unwrap()
    );
    assert!(
        !engine()
            .revoke(&mut tx, t(task, R::Watcher, ali))
            .await
            .unwrap()
    );
    assert!(
        engine()
            .revoke(&mut tx, t(task, R::Owner, ali))
            .await
            .unwrap()
    );
    tx.commit().await.unwrap();
    assert!(access_of(db.pool(), task).await.is_empty());
}

#[tokio::test]
async fn concurrent_changes_leave_no_stale_access() {
    // Two transactions change relations that affect the same page; whichever commits last must
    // see the other's committed change (recomputes are serialized).
    let db = TestDb::new().await;
    let (ali, ayse, can, page, t1, t2) = (id(), id(), id(), id(), id(), id());
    for tuple in [
        t(page, R::Owner, ali),
        t(t1, R::Owner, ayse),
        t(t2, R::Owner, can),
    ] {
        granted(db.pool(), tuple, &engine()).await;
    }
    let link = move |target| t(page, R::LinkedTo, target);
    let pool_a = db.pool().clone();
    let pool_b = db.pool().clone();
    let a = tokio::spawn(async move { granted(&pool_a, link(t1), &engine()).await });
    let b = tokio::spawn(async move { granted(&pool_b, link(t2), &engine()).await });
    a.await.unwrap();
    b.await.unwrap();
    assert_eq!(
        access_of(db.pool(), page).await,
        BTreeMap::from([(ali, ALL), (ayse, VE), (can, VE)])
    );
}

/// `access.revoked` outbox events, oldest first: (item, users).
async fn revoked_events(pool: &PgPool) -> Vec<(Uuid, Vec<Uuid>)> {
    sqlx::query_scalar::<_, serde_json::Value>(
        "SELECT payload FROM outbox WHERE event_type = 'access.revoked' ORDER BY created_at, id",
    )
    .fetch_all(pool)
    .await
    .unwrap()
    .into_iter()
    .map(|p| {
        let e: access::AccessRevoked = serde_json::from_value(p).unwrap();
        (e.item_id, e.user_ids)
    })
    .collect()
}

#[tokio::test]
async fn losing_view_access_publishes_access_revoked() {
    // V10: the realtime layer learns who lost access, in the same transaction.
    let db = TestDb::new().await;
    let (ali, ayse, page, task) = (id(), id(), id(), id());
    for tuple in [
        t(page, R::Owner, ali),
        t(task, R::Owner, ali),
        t(task, R::Watcher, ayse),
        t(page, R::LinkedTo, task),
    ] {
        granted(db.pool(), tuple, &engine()).await;
    }
    assert!(
        revoked_events(db.pool()).await.is_empty(),
        "grants revoke nothing"
    );

    revoked(db.pool(), t(task, R::Watcher, ayse), &engine()).await;
    let mut events = revoked_events(db.pool()).await;
    events.sort();
    let mut expected = vec![(page, vec![ayse]), (task, vec![ayse])];
    expected.sort();
    assert_eq!(events, expected);

    // A rolled-back revoke publishes nothing.
    let mut tx = db.pool().begin().await.unwrap();
    engine()
        .revoke(&mut tx, t(page, R::LinkedTo, task))
        .await
        .unwrap();
    tx.rollback().await.unwrap();
    assert_eq!(revoked_events(db.pool()).await.len(), 2);
}

#[tokio::test]
async fn removing_an_item_clears_its_relations_and_dependents() {
    let db = TestDb::new().await;
    let (ali, ayse, page, task) = (id(), id(), id(), id());
    for tuple in [
        t(page, R::Owner, ali),
        t(task, R::Owner, ali),
        t(task, R::Watcher, ayse),
        t(page, R::LinkedTo, task),
    ] {
        granted(db.pool(), tuple, &engine()).await;
    }
    let mut tx = db.pool().begin().await.unwrap();
    engine().remove_item(&mut tx, task).await.unwrap();
    tx.commit().await.unwrap();
    assert!(access_of(db.pool(), task).await.is_empty());
    // The page lost the inherited viewer but keeps its owner.
    assert_eq!(
        access_of(db.pool(), page).await,
        BTreeMap::from([(ali, ALL)])
    );
    let left: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM access_relations WHERE object_id = $1 OR subject_id = $1",
    )
    .bind(task)
    .fetch_one(db.pool())
    .await
    .unwrap();
    assert_eq!(left, 0);
}

/// Every `item_access` row: (item, user) -> (perms, reasons).
async fn snapshot(pool: &PgPool) -> BTreeMap<(Uuid, Uuid), (i32, serde_json::Value)> {
    sqlx::query_as::<_, (Uuid, Uuid, i32, serde_json::Value)>(
        "SELECT item_id, user_id, perms, reasons FROM item_access",
    )
    .fetch_all(pool)
    .await
    .unwrap()
    .into_iter()
    .map(|(i, u, p, r)| ((i, u), (p, r)))
    .collect()
}

/// T5.2.9: a change to one user's relation writes only that user's rows, in the request or in the
/// deferred job, and the cache ends up exactly as a full recompute of every item leaves it.
#[tokio::test]
async fn a_users_relation_change_matches_a_full_recompute() {
    let db = TestDb::new().await;
    let pool = db.pool();
    let ctx = TestContext::default();
    let (team, ali, ayse, can) = (id(), id(), id(), id());
    let (open, closed, page, notebook, inner) = (id(), id(), id(), id(), id());
    ctx.attrs.lock().unwrap().insert(
        closed,
        ItemAttrs {
            team_visibility: TeamVisibility::Assignees,
            created_by: Some(ali),
            ..ItemAttrs::default()
        },
    );
    // Three affected items at most are written in the request; more are deferred.
    let engine = AccessEngine::new(ctx, AccessConfig { sync_limit: 3 });
    let mut worker = jobs::Worker::new(jobs::WorkerConfig::default());
    engine.register(&mut worker, pool.clone());
    for tuple in [
        t(open, R::OwnedBy, team),
        t(closed, R::OwnedBy, team),
        t(page, R::Owner, can),
        t(page, R::LinkedTo, open),
        t(notebook, R::OwnedBy, team),
        t(inner, R::InNotebook, notebook),
        t(team, R::TeamAdmin, ali),
    ] {
        granted(pool, tuple, &engine).await;
    }
    let full = async |engine: &AccessEngine<TestContext>| {
        let mut tx = pool.begin().await.unwrap();
        for item in [open, closed, page, notebook, inner] {
            engine.recompute(&mut tx, Change::Item(item)).await.unwrap();
        }
        tx.commit().await.unwrap();
    };
    let run_jobs = async |worker: &jobs::Worker| {
        let outcome = worker.run_batch(pool).await.unwrap();
        assert_eq!((outcome.failed, outcome.retried), (0, 0), "{outcome:?}");
    };
    let steps: [(bool, RelationTuple); 6] = [
        // Joins: five affected items, so the widening is deferred to the job.
        (true, t(team, R::TeamMember, ayse)),
        (true, t(closed, R::Assignee, ayse)),
        (true, t(team, R::TeamGuest, can)),
        (true, t(open, R::Watcher, can)),
        // Leaves: removal is synchronous, whatever the size.
        (false, t(team, R::TeamMember, ayse)),
        (false, t(team, R::TeamGuest, can)),
    ];
    for (grant, tuple) in steps {
        if grant {
            granted(pool, tuple, &engine).await;
        } else {
            revoked(pool, tuple, &engine).await;
        }
        run_jobs(&worker).await;
        let incremental = snapshot(pool).await;
        full(&engine).await;
        assert_eq!(snapshot(pool).await, incremental, "after {tuple:?}");
        if tuple == t(team, R::TeamMember, ayse) && grant {
            // The deferred job wrote her rows: the team's open items and the notebook's page.
            assert_eq!(access_of(pool, open).await.get(&ayse), Some(&VE));
            assert_eq!(access_of(pool, inner).await.get(&ayse), Some(&VE));
            assert_eq!(access_of(pool, closed).await.get(&ayse), None);
        }
    }

    // Leaving announced exactly what Ayşe stopped seeing (V10): the team's open items and the
    // notebook's page; the closed item she is still assigned to stays visible to her.
    let ayse_lost: Vec<Uuid> = revoked_events(pool)
        .await
        .into_iter()
        .filter(|(_, users)| users == &[ayse])
        .map(|(item, _)| item)
        .collect();
    let mut expected = vec![open, page, notebook, inner];
    expected.sort();
    let mut got = ayse_lost.clone();
    got.sort();
    assert_eq!(got, expected);

    // A relation recomputed as a mixed change (either way) over a large set: her rows are first
    // only narrowed, then the job widens them; the result is again a full recompute's.
    granted(pool, t(team, R::TeamMember, ayse), &engine).await;
    run_jobs(&worker).await;
    sqlx::query("DELETE FROM access_relations WHERE object_id = $1 AND subject_id = $2")
        .bind(team)
        .bind(ayse)
        .execute(pool)
        .await
        .unwrap();
    let mut tx = pool.begin().await.unwrap();
    let done = engine
        .recompute(&mut tx, Change::Relation(t(team, R::TeamMember, ayse)))
        .await
        .unwrap();
    tx.commit().await.unwrap();
    assert!(done.deferred);
    // Narrowed at once: she sees only what she is assigned to.
    assert_eq!(access_of(pool, open).await.get(&ayse), None);
    run_jobs(&worker).await;
    let incremental = snapshot(pool).await;
    full(&engine).await;
    assert_eq!(snapshot(pool).await, incremental);
}

/// What other modules read through the engine instead of the tables (ADR-0007): an item's
/// members (with since when), a person's relations, a team's items, a notebook's pages and the
/// team's stored role matrix, whose change recomputes the team's items (TK3, V8).
#[tokio::test]
async fn lookups_for_other_modules() {
    let db = TestDb::new().await;
    let pool = db.pool();
    let engine = engine();
    let (ali, ayse, can, team) = (id(), id(), id(), id());
    let (task, notebook, page, team_item) = (id(), id(), id(), id());
    for tuple in [
        t(task, R::Owner, ali),
        t(task, R::Assignee, ayse),
        t(task, R::Watcher, can),
        t(page, R::Owner, ali),
        t(page, R::LinkedTo, task),
        t(notebook, R::Owner, ali),
        t(page, R::InNotebook, notebook),
        t(team, R::TeamAdmin, ali),
        t(team, R::TeamMember, ayse),
        t(team_item, R::OwnedBy, team),
    ] {
        granted(pool, tuple, &engine).await;
    }
    let mut conn = pool.acquire().await.unwrap();

    // Links and notebook membership are not people.
    let mut members = engine.item_members(&mut *conn, task).await.unwrap();
    members.sort_by_key(|tuple| tuple.subject_id());
    let mut expected = vec![
        t(task, R::Owner, ali),
        t(task, R::Assignee, ayse),
        t(task, R::Watcher, can),
    ];
    expected.sort_by_key(|tuple| tuple.subject_id());
    assert_eq!(members, expected);
    let since = engine.item_members_since(&mut *conn, page).await.unwrap();
    assert_eq!(
        since.iter().map(|(tuple, _)| *tuple).collect::<Vec<_>>(),
        [t(page, R::Owner, ali)]
    );
    let mut ayse_relations = engine.relations_of_user(&mut *conn, ayse).await.unwrap();
    ayse_relations.sort_by_key(|tuple| tuple.object_id());
    let mut expected = vec![t(task, R::Assignee, ayse), t(team, R::TeamMember, ayse)];
    expected.sort_by_key(|tuple| tuple.object_id());
    assert_eq!(ayse_relations, expected);
    assert_eq!(
        engine.items_of_team(&mut *conn, team).await.unwrap(),
        [team_item]
    );
    assert_eq!(engine.pages_of(&mut *conn, notebook).await.unwrap(), [page]);

    // The defaults until the admin stores a matrix; storing one recomputes the team's items.
    assert_eq!(
        engine.team_policy(&mut conn, team).await.unwrap(),
        RolePolicy::default()
    );
    assert_eq!(access_of(pool, team_item).await.get(&ayse), Some(&VE));
    let read_only = RolePolicy {
        member: access::Perms::VIEW,
        ..RolePolicy::default()
    };
    let mut tx = pool.begin().await.unwrap();
    engine
        .set_team_policy(&mut tx, team, read_only)
        .await
        .unwrap();
    tx.commit().await.unwrap();
    assert_eq!(
        engine.team_policy(&mut conn, team).await.unwrap(),
        read_only
    );
    assert_eq!(access_of(pool, team_item).await.get(&ayse), Some(&VIEW));
    assert_eq!(access_of(pool, team_item).await.get(&ali), Some(&ALL));
}
