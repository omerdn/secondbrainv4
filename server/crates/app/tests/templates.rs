//! Template gallery (T7.3.3) against Postgres 17: an object made from a template has the
//! template's structure and nothing personal; a template someone cannot see does not exist for
//! them (V1, V9); people cannot publish to the public catalog yet. Requires Docker (or
//! `TEST_DATABASE_URL`).

// Integration-test file: panics are the failure mechanism, including in helpers.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use access::{AccessConfig, AccessEngine, Relation, RelationTuple};
use chrono::{NaiveDate, TimeZone, Utc};
use db::testing::TestDb;
use identity::Validate as _;
use identity::deletion::AccountDeletionHook;
use items::{ItemsAccessContext, ItemsService};
use kernel::{AppError, FixedClock, SharedClock};
use rust_decimal::Decimal;
use templates::{
    CreateTemplateRequest, ForgetTemplates, Modules, TemplateBody, TemplateKind, TemplatePeriod,
    TemplateQuery, TemplateSource, TemplateVisibility, TemplatesService, UpdateTemplateRequest,
    UseTemplateRequest,
};
use uuid::Uuid;

struct World {
    db: TestDb,
    engine: AccessEngine<ItemsAccessContext>,
    clock: SharedClock,
}

impl World {
    async fn new() -> Self {
        Self {
            db: TestDb::new().await,
            engine: AccessEngine::new(ItemsAccessContext, AccessConfig::default()),
            // 4 December 2026, 10:00 UTC.
            clock: Arc::new(FixedClock::new(
                Utc.with_ymd_and_hms(2026, 12, 4, 10, 0, 0).unwrap(),
            )),
        }
    }

    fn pool(&self) -> &sqlx::PgPool {
        self.db.pool()
    }

    fn identity(&self) -> identity::IdentityService {
        identity::IdentityService::new(
            self.pool().clone(),
            Arc::new(kernel::SystemClock),
            identity::EmailSettings {
                sender: Arc::new(kernel::email::RecordingEmailSender::default()),
                web_url: "http://localhost:8081".into(),
            },
        )
    }

    fn friendships(&self) -> social::Friendships {
        social::Friendships::new(
            self.pool().clone(),
            Arc::new(kernel::SystemClock),
            self.identity(),
        )
    }

    fn items(&self) -> ItemsService {
        ItemsService::new(self.pool().clone(), self.clock.clone(), self.engine.clone())
            .with_sharing(Arc::new(self.friendships()))
    }

    fn modules(&self) -> Modules {
        let (pool, clock, perms) = (
            self.pool().clone(),
            self.clock.clone(),
            self.engine.permissions(),
        );
        Modules {
            tasks: tasks::TasksService::new(
                pool.clone(),
                clock.clone(),
                perms.clone(),
                self.items(),
            ),
            routines: routines::RoutinesService::new(
                pool.clone(),
                clock.clone(),
                perms.clone(),
                self.items(),
            ),
            goals: goals::GoalsService::new(
                pool.clone(),
                clock.clone(),
                perms.clone(),
                self.items(),
            ),
            trackers: tracking::TrackerEntries::new(
                pool.clone(),
                clock.clone(),
                perms,
                self.items(),
                self.identity(),
            ),
            notebooks: notebooks::NotebooksService::new(
                pool,
                clock,
                self.engine.clone(),
                self.items(),
            ),
        }
    }

    fn templates(&self) -> TemplatesService {
        TemplatesService {
            pool: self.pool().clone(),
            clock: self.clock.clone(),
            permissions: self.engine.permissions(),
            items: self.items(),
            friendships: self.friendships(),
            identity: self.identity(),
            modules: self.modules(),
        }
    }

    async fn person(&self, name: &str) -> (Uuid, String) {
        let email = format!(
            "{}-{}@example.com",
            name.to_lowercase(),
            Uuid::now_v7().simple()
        );
        let request = identity::model::RegisterRequest {
            email: email.clone(),
            password: "correct horse".into(),
            username: None,
            display_name: Some(name.into()),
            client: identity::model::ClientKind::Native,
            device: None,
            accepted_legal: identity::legal::current_acceptances(),
        }
        .validate()
        .unwrap();
        let (user, _) = self.identity().register(request).await.unwrap();
        (user.id.as_uuid(), user.username)
    }

    async fn befriend(&self, a: Uuid, b: Uuid, b_name: &str) {
        let social = self.friendships();
        social.send(a, b_name).await.unwrap();
        let request = social.incoming(b).await.unwrap()[0].id;
        social.accept(b, request).await.unwrap();
    }

    async fn grant(&self, tuple: RelationTuple) {
        let mut tx = self.pool().begin().await.unwrap();
        self.engine.grant(&mut tx, tuple).await.unwrap();
        tx.commit().await.unwrap();
    }
}

fn day(m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, m, d).unwrap()
}

fn use_req(start: Option<NaiveDate>) -> UseTemplateRequest {
    UseTemplateRequest {
        title: None,
        timezone: "Europe/Istanbul".into(),
        start_date: start,
    }
}

fn from(item_id: Uuid, visibility: TemplateVisibility) -> CreateTemplateRequest {
    CreateTemplateRequest {
        item_id,
        title: None,
        description: None,
        visibility: Some(visibility),
        shared_with: None,
    }
}

async fn goal(m: &Modules, owner: Uuid, title: &str, start: NaiveDate, end: NaiveDate) -> Uuid {
    m.goals
        .create(
            owner,
            goals::CreateGoalRequest {
                title: title.into(),
                description: None,
                start_date: Some(start),
                end_date: Some(end),
                team: None,
            },
        )
        .await
        .unwrap()
        .item
        .id
}

fn next(m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2027, m, d).unwrap()
}

#[tokio::test]
async fn sb2_a_goal_template_carries_its_linked_objects_with_dates_from_the_goal_start() {
    let w = World::new().await;
    let (me, _) = w.person("Ada").await;
    let (friend, friend_name) = w.person("Bora").await;
    w.befriend(me, friend, &friend_name).await;
    let m = w.modules();
    let svc = w.templates();

    let maraton = goal(&m, me, "Maraton", day(11, 1), day(11, 30)).await;
    let task = m
        .tasks
        .create(
            me,
            tasks::CreateTaskRequest {
                title: "Ayakkabı al".into(),
                description: Some("Kişisel not".into()),
                start_date: Some(day(11, 3)),
                due_date: Some(day(11, 10)),
                subtasks: Some(vec![
                    tasks::CreateSubtaskRequest {
                        title: "Mağazaya git".into(),
                    },
                    tasks::CreateSubtaskRequest {
                        title: "Dene".into(),
                    },
                ]),
                team: None,
            },
        )
        .await
        .unwrap();
    // Personal state: one subtask done, a friend editing it.
    m.tasks
        .complete_subtask(me, task.item.id, task.subtasks[0].id)
        .await
        .unwrap();
    let routine = m
        .routines
        .create(
            me,
            routines::CreateRoutineRequest {
                title: "Koşu".into(),
                description: None,
                timezone: "Europe/Istanbul".into(),
                rrule: "FREQ=WEEKLY;BYDAY=MO,WE".into(),
                daily_target: Some(2),
                start_date: Some(day(11, 5)),
                end_date: None,
                reminder_times: Some(vec!["18:30".into()]),
                completion_mode: None,
                rotation: None,
                team: None,
            },
        )
        .await
        .unwrap();
    let tracker = m
        .trackers
        .create_tracker(
            me,
            tracking::CreateTrackerRequest {
                title: "Mesafe".into(),
                description: None,
                unit: "km".into(),
                target_value: Decimal::from(120),
                period: tracking::Period::Range {
                    start: day(11, 1),
                    end: day(11, 30),
                },
                aggregation: tracking::Aggregation::Sum,
                direction: tracking::Direction::Increase,
                team: None,
            },
        )
        .await
        .unwrap();
    let notebook = m.notebooks.ensure_default(me, "Defterim").await.unwrap();
    let page = m
        .notebooks
        .create_page(
            me,
            notebook,
            notebooks::CreatePageRequest {
                title: "Antrenman planı".into(),
            },
        )
        .await
        .unwrap();
    for item in [task.item.id, routine.item.id, tracker.item.id, page.item.id] {
        m.goals.link(me, maraton, item).await.unwrap();
    }
    w.grant(RelationTuple::new(task.item.id, Relation::Editor, friend))
        .await;

    let template = svc
        .create(me, from(maraton, TemplateVisibility::Private))
        .await
        .unwrap();
    assert_eq!(template.kind, TemplateKind::Goal);
    let TemplateBody::Goal {
        duration_days,
        tasks,
        routines,
        trackers,
        pages,
    } = template.body.clone()
    else {
        panic!("not a goal template");
    };
    assert_eq!(duration_days, 29);
    assert_eq!(
        tasks,
        vec![templates::TemplateTask {
            title: "Ayakkabı al".into(),
            subtasks: vec!["Mağazaya git".into(), "Dene".into()],
            start_day: Some(2),
            due_day: Some(9),
        }]
    );
    assert_eq!(
        (
            routines.len(),
            routines[0].start_day,
            routines[0].daily_target
        ),
        (1, 4, 2)
    );
    assert_eq!(
        (trackers[0].period, trackers[0].start_day),
        (TemplatePeriod::Range { days: 29 }, 0)
    );
    assert_eq!(pages, ["Antrenman planı"]);

    // Used from 10 December: everything again, the caller's own, dated from that day and linked.
    let used = svc
        .use_template(me, template.id, use_req(Some(day(12, 10))))
        .await
        .unwrap();
    assert_eq!(used.kind, TemplateKind::Goal);
    let copy = m.goals.goal(me, used.item_id).await.unwrap();
    assert_ne!(copy.item.id, maraton);
    assert_eq!((copy.start_date, copy.end_date), (day(12, 10), next(1, 8)));
    let linked = |kind: &str| {
        copy.links
            .iter()
            .filter(|l| l.item.kind == kind)
            .map(|l| l.item.id)
            .collect::<Vec<_>>()
    };
    let [new_task] = linked("task")[..] else {
        panic!("one task");
    };
    let new_task = m.tasks.task(me, new_task).await.unwrap();
    assert_ne!(new_task.item.id, task.item.id);
    assert_eq!(
        (new_task.start_date, new_task.due_date),
        (Some(day(12, 12)), Some(day(12, 19)))
    );
    assert!(new_task.subtasks.iter().all(|s| s.done_at.is_none()));
    assert_eq!(new_task.item.description, None, "nothing personal");
    assert_eq!(
        new_task.member_ids,
        vec![me],
        "the friend is not carried over"
    );
    let [new_routine] = linked("routine")[..] else {
        panic!("one routine");
    };
    let new_routine = m.routines.routine(me, new_routine).await.unwrap();
    assert_eq!(new_routine.start_date, day(12, 14));
    assert_eq!(new_routine.versions[0].rrule, "FREQ=WEEKLY;BYDAY=MO,WE");
    let [new_tracker] = linked("tracker")[..] else {
        panic!("one tracker");
    };
    assert_eq!(
        m.trackers.tracker(me, new_tracker).await.unwrap().period,
        tracking::Period::Range {
            start: day(12, 10),
            end: next(1, 8)
        }
    );
    let [new_page] = linked("page")[..] else {
        panic!("one page");
    };
    assert_ne!(new_page, page.item.id);
    // The friend sees none of it.
    assert!(matches!(
        m.goals.goal(friend, copy.item.id).await,
        Err(AppError::NotFound)
    ));
    assert!(matches!(
        m.tasks.task(friend, new_task.item.id).await,
        Err(AppError::NotFound)
    ));
}

#[tokio::test]
async fn sb1_only_a_goal_becomes_a_template_and_older_templates_read_as_goals() {
    let w = World::new().await;
    let (me, _) = w.person("Ada").await;
    let m = w.modules();
    let svc = w.templates();
    let task = m
        .tasks
        .create(
            me,
            tasks::CreateTaskRequest {
                title: "Plan".into(),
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
    assert!(matches!(
        svc.create(me, from(task.item.id, TemplateVisibility::Private))
            .await,
        Err(AppError::Validation(_))
    ));

    // A task template saved before ŞB1 stays stored as it was and reads as a goal template.
    let old = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO templates (id, owner_id, kind, title, body, visibility, created_at, updated_at) \
         VALUES ($1, $2, 'task', 'Taşınma', $3, 'private', now(), now())",
    )
    .bind(old)
    .bind(me)
    .bind(serde_json::json!({"kind": "task", "subtasks": ["Koli al"], "duration_days": 14}))
    .execute(w.pool())
    .await
    .unwrap();
    let read = svc.get(me, old).await.unwrap();
    assert_eq!(read.kind, TemplateKind::Goal);
    assert!(matches!(
        &read.body,
        TemplateBody::Goal { duration_days: 14, tasks, .. } if tasks.len() == 1 && tasks[0].title == "Taşınma"
    ));
    let used = svc
        .use_template(me, old, use_req(Some(day(12, 10))))
        .await
        .unwrap();
    let made = m.goals.goal(me, used.item_id).await.unwrap();
    assert_eq!(made.item.title, "Taşınma");
    assert_eq!(made.links.len(), 1);
    let copy = m.tasks.task(me, made.links[0].item.id).await.unwrap();
    assert_eq!(copy.due_date, Some(day(12, 24)));

    // The catalog is goal templates; a kind other than goal finds nothing.
    let all = svc.list(me, TemplateQuery::default()).await.unwrap();
    assert!(all.iter().all(|t| t.kind == TemplateKind::Goal));
    let tasks = svc
        .list(
            me,
            TemplateQuery {
                kind: Some(TemplateKind::Task),
                q: None,
            },
        )
        .await
        .unwrap();
    assert!(tasks.is_empty());
}

#[tokio::test]
async fn v9_a_template_is_seen_only_by_its_owner_and_friends_it_is_shared_with() {
    let w = World::new().await;
    let (me, _) = w.person("Ada").await;
    let (friend, friend_name) = w.person("Bora").await;
    let (stranger, _) = w.person("Cem").await;
    w.befriend(me, friend, &friend_name).await;
    let m = w.modules();
    let svc = w.templates();

    let secret = goal(&m, me, "Gizli proje", day(12, 1), day(12, 31)).await;
    let private = svc
        .create(me, from(secret, TemplateVisibility::Private))
        .await
        .unwrap();
    let shared = svc
        .create(
            me,
            CreateTemplateRequest {
                title: Some("Paylaşılan plan".into()),
                ..from(secret, TemplateVisibility::Friends)
            },
        )
        .await
        .unwrap();

    let titles = |list: &[templates::Template]| -> Vec<String> {
        list.iter()
            .filter(|t| t.source != TemplateSource::System)
            .map(|t| t.title.clone())
            .collect()
    };

    // The owner sees both as their own.
    let mine = svc.list(me, TemplateQuery::default()).await.unwrap();
    assert_eq!(titles(&mine).len(), 2);

    // The friend sees only the shared one, with its author.
    let theirs = svc.list(friend, TemplateQuery::default()).await.unwrap();
    assert_eq!(titles(&theirs), ["Paylaşılan plan"]);
    let seen = theirs.iter().find(|t| t.id == shared.id).unwrap();
    assert_eq!(seen.source, TemplateSource::Friend);
    assert_eq!(seen.author.as_deref(), Some("Ada"));
    assert!(matches!(
        svc.get(friend, private.id).await,
        Err(AppError::NotFound)
    ));
    // Seen but not theirs: cannot change it.
    assert!(matches!(
        svc.update(friend, shared.id, UpdateTemplateRequest::default())
            .await,
        Err(AppError::Forbidden)
    ));
    // They can use it; the copy is theirs.
    let used = svc
        .use_template(friend, shared.id, use_req(None))
        .await
        .unwrap();
    assert_eq!(
        m.goals.goal(friend, used.item_id).await.unwrap().item.owner,
        items::Owner::User { user_id: friend }
    );

    // A stranger sees neither, not in the list, not by id, not in search, not through errors.
    let none = svc.list(stranger, TemplateQuery::default()).await.unwrap();
    assert!(titles(&none).is_empty());
    let search = svc
        .list(
            stranger,
            TemplateQuery {
                kind: None,
                q: Some("plan".into()),
            },
        )
        .await
        .unwrap();
    assert!(search.iter().all(|t| t.source == TemplateSource::System));
    for id in [private.id, shared.id] {
        for result in [
            svc.get(stranger, id).await.map(|_| ()),
            svc.use_template(stranger, id, use_req(None))
                .await
                .map(|_| ()),
            svc.update(stranger, id, UpdateTemplateRequest::default())
                .await
                .map(|_| ()),
            svc.delete(stranger, id).await,
        ] {
            let err = result.unwrap_err();
            assert!(matches!(err, AppError::NotFound), "{err:?}");
            assert!(!err.to_string().contains("plan") && !err.to_string().contains("Gizli"));
        }
    }
    // Nor can anyone make a template from an object they cannot see.
    assert!(matches!(
        svc.create(stranger, from(secret, TemplateVisibility::Private))
            .await,
        Err(AppError::NotFound)
    ));

    // Once no longer friends, the shared template is gone for them.
    w.friendships().unfriend(friend, me).await.unwrap();
    assert!(matches!(
        svc.get(friend, shared.id).await,
        Err(AppError::NotFound)
    ));
    let after = svc.list(friend, TemplateQuery::default()).await.unwrap();
    assert!(titles(&after).is_empty());
}

#[tokio::test]
async fn the_public_catalog_is_only_system_templates() {
    let w = World::new().await;
    let (me, _) = w.person("Ada").await;
    let (stranger, _) = w.person("Cem").await;
    let m = w.modules();
    let svc = w.templates();
    let plan = goal(&m, me, "Plan", day(12, 1), day(12, 31)).await;
    assert!(matches!(
        svc.create(me, from(plan, TemplateVisibility::Public)).await,
        Err(AppError::Validation(_))
    ));
    let t = svc
        .create(me, from(plan, TemplateVisibility::Private))
        .await
        .unwrap();
    assert!(matches!(
        svc.update(
            me,
            t.id,
            UpdateTemplateRequest {
                visibility: Some(TemplateVisibility::Public),
                ..UpdateTemplateRequest::default()
            }
        )
        .await,
        Err(AppError::Validation(_))
    ));

    let catalog = svc.list(stranger, TemplateQuery::default()).await.unwrap();
    assert!(!catalog.is_empty());
    assert!(
        catalog
            .iter()
            .all(|t| t.source == TemplateSource::System
                && t.visibility == TemplateVisibility::Public)
    );
    // System templates cannot be changed, but can be used.
    let system = catalog[0].id;
    assert!(matches!(
        svc.delete(me, system).await,
        Err(AppError::Forbidden)
    ));
    // ŞB1: every system template is a goal template that brings its linked objects.
    assert!(catalog.iter().all(|t| t.kind == TemplateKind::Goal));
    let project = svc
        .list(
            stranger,
            TemplateQuery {
                kind: Some(TemplateKind::Goal),
                q: Some("Taşınma".into()),
            },
        )
        .await
        .unwrap()[0]
        .id;
    let used = svc
        .use_template(stranger, project, use_req(None))
        .await
        .unwrap();
    let made = m.goals.goal(stranger, used.item_id).await.unwrap();
    let kinds: Vec<&str> = made.links.iter().map(|l| l.item.kind.as_str()).collect();
    assert_eq!(kinds.iter().filter(|k| **k == "task").count(), 3);
    assert_eq!(kinds.iter().filter(|k| **k == "page").count(), 1);
}

#[tokio::test]
async fn templates_go_with_the_account() {
    let w = World::new().await;
    let (me, _) = w.person("Ada").await;
    let m = w.modules();
    let svc = w.templates();
    let plan = goal(&m, me, "Plan", day(12, 1), day(12, 31)).await;
    let t = svc
        .create(me, from(plan, TemplateVisibility::Private))
        .await
        .unwrap();
    ForgetTemplates(w.pool().clone())
        .before_delete(me)
        .await
        .unwrap();
    assert!(matches!(svc.get(me, t.id).await, Err(AppError::NotFound)));
}

#[tokio::test]
async fn sb3_a_template_shared_with_chosen_friends_is_seen_only_by_them() {
    let w = World::new().await;
    let (me, _) = w.person("Ada").await;
    let (ali, ali_name) = w.person("Ali").await;
    let (bora, bora_name) = w.person("Bora").await;
    let (stranger, _) = w.person("Cem").await;
    w.befriend(me, ali, &ali_name).await;
    w.befriend(me, bora, &bora_name).await;
    let m = w.modules();
    let svc = w.templates();
    let plan = goal(&m, me, "Plan", day(12, 1), day(12, 31)).await;
    let mine = |list: Vec<templates::Template>| -> Vec<Uuid> {
        list.into_iter()
            .filter(|t| t.source != TemplateSource::System)
            .map(|t| t.id)
            .collect()
    };

    // V1: only friends, and at least one.
    for people in [vec![stranger], vec![]] {
        assert!(matches!(
            svc.create(
                me,
                CreateTemplateRequest {
                    shared_with: Some(people),
                    ..from(plan, TemplateVisibility::Selected)
                },
            )
            .await,
            Err(AppError::Validation(_))
        ));
    }
    let t = svc
        .create(
            me,
            CreateTemplateRequest {
                shared_with: Some(vec![ali, ali]),
                ..from(plan, TemplateVisibility::Selected)
            },
        )
        .await
        .unwrap();
    assert_eq!(t.shared_with, vec![ali]);
    // The chosen friend sees it as shared with them; another friend and a stranger do not.
    assert_eq!(
        mine(svc.list(ali, TemplateQuery::default()).await.unwrap()),
        vec![t.id]
    );
    let seen = svc.get(ali, t.id).await.unwrap();
    assert_eq!(seen.source, TemplateSource::Friend);
    assert!(seen.shared_with.is_empty(), "only the owner sees the list");
    for other in [bora, stranger] {
        assert!(mine(svc.list(other, TemplateQuery::default()).await.unwrap()).is_empty());
        assert!(matches!(
            svc.get(other, t.id).await,
            Err(AppError::NotFound)
        ));
        assert!(matches!(
            svc.use_template(other, t.id, use_req(None)).await,
            Err(AppError::NotFound)
        ));
    }

    // Adding a friend shows it to them; the owner sees whom it goes to.
    let t = svc
        .update(
            me,
            t.id,
            UpdateTemplateRequest {
                shared_with: Some(vec![ali, bora]),
                ..UpdateTemplateRequest::default()
            },
        )
        .await
        .unwrap();
    let mut both = vec![ali, bora];
    both.sort_unstable();
    assert_eq!(t.shared_with, both);
    assert_eq!(svc.get(me, t.id).await.unwrap().shared_with, both);
    assert!(svc.get(bora, t.id).await.is_ok());
    svc.use_template(bora, t.id, use_req(None)).await.unwrap();

    // No longer friends: gone for them, though still on the list.
    w.friendships().unfriend(bora, me).await.unwrap();
    assert!(matches!(svc.get(bora, t.id).await, Err(AppError::NotFound)));

    // All friends, then private: the list is cleared and the template is the owner's alone.
    let t = svc
        .update(
            me,
            t.id,
            UpdateTemplateRequest {
                visibility: Some(TemplateVisibility::Friends),
                ..UpdateTemplateRequest::default()
            },
        )
        .await
        .unwrap();
    assert!(t.shared_with.is_empty());
    assert!(svc.get(ali, t.id).await.is_ok());
    svc.update(
        me,
        t.id,
        UpdateTemplateRequest {
            visibility: Some(TemplateVisibility::Private),
            ..UpdateTemplateRequest::default()
        },
    )
    .await
    .unwrap();
    assert!(matches!(svc.get(ali, t.id).await, Err(AppError::NotFound)));
    // Shared by name without anyone named is refused.
    assert!(matches!(
        svc.update(
            me,
            t.id,
            UpdateTemplateRequest {
                visibility: Some(TemplateVisibility::Selected),
                ..UpdateTemplateRequest::default()
            },
        )
        .await,
        Err(AppError::Validation(_))
    ));

    // A recipient's account deletion removes them from the lists.
    let t = svc
        .update(
            me,
            t.id,
            UpdateTemplateRequest {
                visibility: Some(TemplateVisibility::Selected),
                shared_with: Some(vec![ali]),
                ..UpdateTemplateRequest::default()
            },
        )
        .await
        .unwrap();
    ForgetTemplates(w.pool().clone())
        .before_delete(ali)
        .await
        .unwrap();
    assert!(svc.get(me, t.id).await.unwrap().shared_with.is_empty());
}
