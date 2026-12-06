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
    }
}

#[tokio::test]
async fn a_task_from_a_template_has_its_structure_and_nothing_personal() {
    let w = World::new().await;
    let (me, _) = w.person("Ada").await;
    let (friend, friend_name) = w.person("Bora").await;
    w.befriend(me, friend, &friend_name).await;
    let m = w.modules();

    let task = m
        .tasks
        .create(
            me,
            tasks::CreateTaskRequest {
                title: "Taşınma".into(),
                description: Some("Yeni ev".into()),
                start_date: Some(day(11, 1)),
                due_date: Some(day(11, 15)),
                subtasks: Some(vec![
                    tasks::CreateSubtaskRequest {
                        title: "Koli al".into(),
                    },
                    tasks::CreateSubtaskRequest {
                        title: "Nakliye".into(),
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
    w.grant(RelationTuple::new(task.item.id, Relation::Editor, friend))
        .await;

    let svc = w.templates();
    let template = svc
        .create(me, from(task.item.id, TemplateVisibility::Private))
        .await
        .unwrap();
    assert_eq!(
        template.body,
        TemplateBody::Task {
            subtasks: vec!["Koli al".into(), "Nakliye".into()],
            duration_days: Some(14),
        }
    );

    let used = svc
        .use_template(me, template.id, use_req(Some(day(12, 10))))
        .await
        .unwrap();
    assert_eq!(used.kind, TemplateKind::Task);
    let copy = m.tasks.task(me, used.item_id).await.unwrap();
    assert_ne!(copy.item.id, task.item.id);
    assert_eq!(copy.item.title, "Taşınma");
    assert_eq!(copy.start_date, Some(day(12, 10)));
    assert_eq!(copy.due_date, Some(day(12, 24)));
    let titles: Vec<&str> = copy.subtasks.iter().map(|s| s.title.as_str()).collect();
    assert_eq!(titles, ["Koli al", "Nakliye"]);
    assert!(copy.subtasks.iter().all(|s| s.done_at.is_none()));
    assert!(copy.tags.is_empty() && copy.pages.is_empty());
    assert_eq!(copy.member_ids, vec![me], "the friend is not carried over");
    // The friend cannot see the copy.
    assert!(matches!(
        m.tasks.task(friend, copy.item.id).await,
        Err(AppError::NotFound)
    ));
}

#[tokio::test]
async fn routines_trackers_goals_and_notebooks_round_trip() {
    let w = World::new().await;
    let (me, _) = w.person("Ada").await;
    let m = w.modules();
    let svc = w.templates();

    let routine = m
        .routines
        .create(
            me,
            routines::CreateRoutineRequest {
                title: "Spor".into(),
                description: None,
                timezone: "Europe/Istanbul".into(),
                rrule: "FREQ=WEEKLY;BYDAY=MO,WE".into(),
                daily_target: Some(2),
                start_date: Some(day(11, 2)),
                end_date: None,
                reminder_times: Some(vec!["18:30".into()]),
                completion_mode: None,
                rotation: None,
                team: None,
            },
        )
        .await
        .unwrap();
    let t = svc
        .create(me, from(routine.item.id, TemplateVisibility::Private))
        .await
        .unwrap();
    let used = svc.use_template(me, t.id, use_req(None)).await.unwrap();
    let copy = m.routines.routine(me, used.item_id).await.unwrap();
    assert_eq!(copy.start_date, day(12, 4), "today in the caller's zone");
    assert_eq!(copy.reminder_times, vec!["18:30".to_owned()]);
    assert_eq!(copy.versions[0].rrule, "FREQ=WEEKLY;BYDAY=MO,WE");
    assert_eq!(copy.versions[0].daily_target, 2);

    let tracker = m
        .trackers
        .create_tracker(
            me,
            tracking::CreateTrackerRequest {
                title: "Koşu".into(),
                description: None,
                unit: "km".into(),
                target_value: Decimal::from(42),
                period: tracking::Period::Range {
                    start: day(10, 1),
                    end: day(10, 31),
                },
                aggregation: tracking::Aggregation::Sum,
                direction: tracking::Direction::Increase,
                team: None,
            },
        )
        .await
        .unwrap();
    let t = svc
        .create(me, from(tracker.item.id, TemplateVisibility::Private))
        .await
        .unwrap();
    assert!(matches!(
        t.body,
        TemplateBody::Tracker {
            period: TemplatePeriod::Range { days: 30 },
            ..
        }
    ));
    let used = svc
        .use_template(me, t.id, use_req(Some(day(12, 1))))
        .await
        .unwrap();
    let copy = m.trackers.tracker(me, used.item_id).await.unwrap();
    assert_eq!(copy.unit, "km");
    assert_eq!(
        copy.period,
        tracking::Period::Range {
            start: day(12, 1),
            end: day(12, 31)
        }
    );

    let goal = m
        .goals
        .create(
            me,
            goals::CreateGoalRequest {
                title: "Maraton".into(),
                description: None,
                start_date: Some(day(1, 1)),
                end_date: Some(day(3, 31)),
                team: None,
            },
        )
        .await
        .unwrap();
    let t = svc
        .create(me, from(goal.item.id, TemplateVisibility::Private))
        .await
        .unwrap();
    let used = svc
        .use_template(me, t.id, use_req(Some(day(12, 1))))
        .await
        .unwrap();
    let copy = m.goals.goal(me, used.item_id).await.unwrap();
    assert_eq!(
        (
            copy.start_date,
            copy.end_date
                .signed_duration_since(copy.start_date)
                .num_days()
        ),
        (day(12, 1), 89)
    );
    assert!(copy.links.is_empty());

    let notebook = m
        .notebooks
        .create(
            me,
            notebooks::CreateNotebookRequest {
                title: "Proje".into(),
                description: None,
            },
        )
        .await
        .unwrap();
    for title in ["Amaç", "Kararlar"] {
        m.notebooks
            .create_page(
                me,
                notebook.item.id,
                notebooks::CreatePageRequest {
                    title: title.into(),
                },
            )
            .await
            .unwrap();
    }
    let t = svc
        .create(me, from(notebook.item.id, TemplateVisibility::Private))
        .await
        .unwrap();
    let used = svc.use_template(me, t.id, use_req(None)).await.unwrap();
    let copy = m.notebooks.notebook(me, used.item_id).await.unwrap();
    // The fixed clock gives every page the same time, so compare without order.
    let mut pages: Vec<&str> = copy.pages.iter().map(|p| p.item.title.as_str()).collect();
    pages.sort_unstable();
    assert_eq!(pages, ["Amaç", "Kararlar"]);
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

    let task = m
        .tasks
        .create(
            me,
            tasks::CreateTaskRequest {
                title: "Gizli proje".into(),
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
    let private = svc
        .create(me, from(task.item.id, TemplateVisibility::Private))
        .await
        .unwrap();
    let shared = svc
        .create(
            me,
            CreateTemplateRequest {
                title: Some("Paylaşılan plan".into()),
                ..from(task.item.id, TemplateVisibility::Friends)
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
        m.tasks.task(friend, used.item_id).await.unwrap().member_ids,
        vec![friend]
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
        svc.create(stranger, from(task.item.id, TemplateVisibility::Private))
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
        svc.create(me, from(task.item.id, TemplateVisibility::Public))
            .await,
        Err(AppError::Validation(_))
    ));
    let t = svc
        .create(me, from(task.item.id, TemplateVisibility::Private))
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
    let filtered = svc
        .list(
            stranger,
            TemplateQuery {
                kind: Some(TemplateKind::Notebook),
                q: None,
            },
        )
        .await
        .unwrap();
    assert!(filtered.iter().all(|t| t.kind == TemplateKind::Notebook));
    let notebook = filtered[0].id;
    let used = svc
        .use_template(stranger, notebook, use_req(None))
        .await
        .unwrap();
    assert!(
        !m.notebooks
            .notebook(stranger, used.item_id)
            .await
            .unwrap()
            .pages
            .is_empty()
    );
}

#[tokio::test]
async fn templates_go_with_the_account() {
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
    let t = svc
        .create(me, from(task.item.id, TemplateVisibility::Private))
        .await
        .unwrap();
    ForgetTemplates(w.pool().clone())
        .before_delete(me)
        .await
        .unwrap();
    assert!(matches!(svc.get(me, t.id).await, Err(AppError::NotFound)));
}
