//! Linking items to goals and membership through goals (PRD D8, D9, ADR-0029, T7.7.23) against
//! a real Postgres 17. Requires Docker (or `TEST_DATABASE_URL`).

// Integration-test file: panics are the failure mechanism, including in helpers.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use access::{
    AccessConfig, AccessEngine, DefaultAccessContext, GoalLinkRefusal, GoalLinkRule, Perms,
    Relation as R, RelationTuple,
};
use db::testing::TestDb;
use uuid::Uuid;

fn id() -> Uuid {
    Uuid::now_v7()
}

fn t(object: Uuid, relation: R, subject: Uuid) -> RelationTuple {
    RelationTuple::new(object, relation, subject)
}

struct World {
    db: TestDb,
    engine: AccessEngine<DefaultAccessContext>,
}

impl World {
    async fn new() -> Self {
        Self {
            db: TestDb::new().await,
            engine: AccessEngine::new(DefaultAccessContext, AccessConfig::default()),
        }
    }

    async fn grant(&self, tuples: &[RelationTuple]) {
        let mut tx = self.db.pool().begin().await.unwrap();
        for tuple in tuples {
            self.engine.grant(&mut tx, *tuple).await.unwrap();
        }
        tx.commit().await.unwrap();
    }

    async fn revoke(&self, tuple: RelationTuple) {
        let mut tx = self.db.pool().begin().await.unwrap();
        self.engine.revoke(&mut tx, tuple).await.unwrap();
        tx.commit().await.unwrap();
    }

    async fn share(&self, item: Uuid, goal: Uuid, on: bool) {
        let mut tx = self.db.pool().begin().await.unwrap();
        if on {
            self.engine
                .share_via_goal(&mut tx, item, goal)
                .await
                .unwrap();
        } else {
            self.engine
                .unshare_via_goal(&mut tx, item, goal)
                .await
                .unwrap();
        }
        tx.commit().await.unwrap();
    }

    async fn sees(&self, user: Uuid, item: Uuid) -> bool {
        self.engine
            .permissions()
            .check(self.db.pool(), user, item, Perms::VIEW)
            .await
            .unwrap()
    }

    async fn rule(
        &self,
        actor: Uuid,
        goal: Uuid,
        item: Uuid,
    ) -> Result<GoalLinkRule, GoalLinkRefusal> {
        let mut conn = self.db.pool().acquire().await.unwrap();
        self.engine
            .permissions()
            .goal_link(&mut conn, actor, goal, item)
            .await
            .unwrap()
    }

    async fn members(&self, item: Uuid) -> Vec<(Uuid, Uuid)> {
        let mut found = self
            .engine
            .via_goal_members(self.db.pool(), item)
            .await
            .unwrap();
        found.sort_unstable();
        found
    }
}

#[tokio::test]
async fn d8_conditions_are_read_from_who_sees_each_side() {
    let w = World::new().await;
    let (ali, ayse, cem, goal) = (id(), id(), id(), id());
    let (own, unshared, shared, outside) = (id(), id(), id(), id());
    w.grant(&[
        t(goal, R::Owner, ali),
        t(goal, R::Assignee, ayse),
        t(own, R::Owner, ali),
        t(unshared, R::Owner, ayse),
        t(shared, R::Owner, ayse),
        t(shared, R::Watcher, ali),
        t(outside, R::Owner, ali),
        t(outside, R::Watcher, cem),
    ])
    .await;
    assert_eq!(
        w.rule(ali, goal, own).await,
        Ok(GoalLinkRule::OwnItemOwnGoal)
    );
    assert_eq!(
        w.rule(ayse, goal, unshared).await,
        Ok(GoalLinkRule::OwnUnsharedItem)
    );
    assert_eq!(
        w.rule(ali, goal, shared).await,
        Ok(GoalLinkRule::SameMembers)
    );
    assert_eq!(
        w.rule(ali, goal, outside).await,
        Err(GoalLinkRefusal::OutsideGoal)
    );
    assert_eq!(
        w.rule(cem, goal, outside).await,
        Err(GoalLinkRefusal::NotGoalManager)
    );
    // A team's goal keeps the team rules.
    let (team, team_goal) = (id(), id());
    w.grant(&[t(team, R::TeamAdmin, ali), t(team_goal, R::OwnedBy, team)])
        .await;
    assert_eq!(
        w.rule(ali, team_goal, outside).await,
        Ok(GoalLinkRule::Team)
    );
}

#[tokio::test]
async fn d9_membership_through_a_goal_follows_the_goal_and_keeps_direct_roles() {
    let w = World::new().await;
    let (ali, ayse, cem, goal, task) = (id(), id(), id(), id(), id());
    w.grant(&[
        t(goal, R::Owner, ali),
        t(goal, R::Watcher, ayse),
        t(task, R::Owner, ali),
    ])
    .await;
    // V7 before, nothing written by the preview.
    let mut conn = w.db.pool().acquire().await.unwrap();
    let preview = w
        .engine
        .permissions()
        .preview_goal_link(&mut conn, ali, goal, task)
        .await
        .unwrap()
        .unwrap();
    drop(conn);
    assert_eq!(preview.len(), 1);
    assert_eq!(preview[0].new_viewers, vec![ayse]);
    assert!(!w.sees(ayse, task).await);

    w.share(task, goal, true).await;
    assert!(w.sees(ayse, task).await);
    assert_eq!(w.members(task).await, vec![(ayse, goal)]);
    // Sharing twice changes nothing.
    w.share(task, goal, true).await;
    assert_eq!(w.members(task).await, vec![(ayse, goal)]);
    // The owner never watches their own item through the goal.
    assert!(!w.members(task).await.iter().any(|(user, _)| *user == ali));

    // Someone joining the goal joins the task; leaving the goal ends it.
    w.grant(&[t(goal, R::Assignee, cem)]).await;
    assert!(w.sees(cem, task).await);
    w.revoke(t(goal, R::Assignee, cem)).await;
    assert!(!w.sees(cem, task).await);

    // A direct role is not the goal's: revoking it leaves the goal's, and the other way round.
    w.grant(&[t(task, R::Watcher, ayse)]).await;
    let listed = w.engine.item_members(w.db.pool(), task).await.unwrap();
    assert_eq!(listed.iter().filter(|m| m.subject_id() == ayse).count(), 1);
    assert!(
        w.engine
            .via_goal_only(w.db.pool(), task)
            .await
            .unwrap()
            .is_empty()
    );
    w.revoke(t(task, R::Watcher, ayse)).await;
    assert!(w.sees(ayse, task).await);
    assert_eq!(
        w.engine.via_goal_only(w.db.pool(), task).await.unwrap(),
        vec![ayse]
    );
    w.grant(&[t(task, R::Watcher, ayse)]).await;
    w.share(task, goal, false).await;
    assert!(w.sees(ayse, task).await);
    assert!(w.members(task).await.is_empty());
    w.revoke(t(task, R::Watcher, ayse)).await;
    assert!(!w.sees(ayse, task).await);
}

#[tokio::test]
async fn d9_a_new_owner_of_the_item_stops_watching_it_through_the_goal() {
    let w = World::new().await;
    let (ali, ayse, goal, task) = (id(), id(), id(), id());
    w.grant(&[
        t(goal, R::Owner, ali),
        t(goal, R::Watcher, ayse),
        t(task, R::Owner, ali),
    ])
    .await;
    w.share(task, goal, true).await;
    assert_eq!(w.members(task).await, vec![(ayse, goal)]);
    // N5: ownership moves to Ayşe; Ali stays as assignee, and now watches through the goal.
    let mut tx = w.db.pool().begin().await.unwrap();
    w.engine
        .grant(&mut tx, t(task, R::Owner, ayse))
        .await
        .unwrap();
    w.engine
        .revoke(&mut tx, t(task, R::Owner, ali))
        .await
        .unwrap();
    w.engine
        .grant(&mut tx, t(task, R::Assignee, ali))
        .await
        .unwrap();
    tx.commit().await.unwrap();
    assert_eq!(w.members(task).await, vec![(ali, goal)]);
}

#[tokio::test]
async fn d9_removing_the_goal_or_the_item_drops_what_came_through_it() {
    let w = World::new().await;
    let (ali, ayse, goal, task, other) = (id(), id(), id(), id(), id());
    w.grant(&[
        t(goal, R::Owner, ali),
        t(goal, R::Watcher, ayse),
        t(task, R::Owner, ali),
        t(other, R::Owner, ali),
    ])
    .await;
    w.share(task, goal, true).await;
    w.share(other, goal, true).await;
    let mut tx = w.db.pool().begin().await.unwrap();
    w.engine.remove_item(&mut tx, task).await.unwrap();
    tx.commit().await.unwrap();
    assert!(w.members(task).await.is_empty());
    assert!(w.sees(ayse, other).await);
    let mut tx = w.db.pool().begin().await.unwrap();
    w.engine.remove_item(&mut tx, goal).await.unwrap();
    tx.commit().await.unwrap();
    assert!(!w.sees(ayse, other).await);
    assert!(w.sees(ali, other).await);
}
