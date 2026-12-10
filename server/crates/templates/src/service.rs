//! The template service: the gallery, making a template from a goal, using one (T7.3.3,
//! T7.7.44). Templates are goal templates only (ŞB1): saving one keeps the goal and what is
//! linked to it (ŞB2); using one makes all of it again, the caller's own and linked.
//!
//! Visibility (V1, V9): a template is seen by its owner; one shared with friends also by the
//! owner's friends (not while either blocks the other); system templates by everyone. A
//! template someone cannot see answers [`AppError::NotFound`] everywhere, as if it did not exist.
//!
//! Objects are read and created through their modules' services (ADR-0007), so the template
//! takes only what those services return and the caller may see, and the new object is the
//! caller's own, as if they had made it by hand.

use std::collections::HashMap;
use std::str::FromStr;

use access::{PermissionService, Perms};
use chrono::{DateTime, NaiveDate, Utc};
use chrono_tz::Tz;
use goals::{CreateGoalRequest, GoalsService};
use items::{ItemsAccessContext, ItemsService};
use kernel::validation::FieldErrorCode;
use kernel::{AppError, SharedClock};
use notebooks::{CreatePageRequest, NotebooksService};
use routines::{CreateRoutineRequest, RoutinesService};
use social::Friendships;
use sqlx::PgPool;
use sqlx::types::Json;
use tasks::{CreateSubtaskRequest, CreateTaskRequest, TasksService};
use tracking::{CreateTrackerRequest, TrackerEntries};
use uuid::Uuid;

use crate::model::{
    CreateTemplateRequest, MAX_PARTS, Template, TemplateBody, TemplateKind, TemplateQuery,
    TemplateRoutine, TemplateSource, TemplateTask, TemplateTracker, TemplateVisibility,
    UpdateTemplateRequest, UseTemplateRequest, UsedTemplate, after, as_goal, check_text,
    check_visibility, clean_titles, dated_period, day_of, invalid, matches, span_days,
    template_period,
};
use crate::system;

/// The most own or friends' templates one gallery list returns.
pub const LIST_LIMIT: i64 = 200;

fn internal(err: impl std::error::Error + Send + Sync + 'static) -> AppError {
    AppError::Internal(Box::new(err))
}

/// The modules a template reads from and creates through.
#[derive(Clone)]
pub struct Modules {
    pub tasks: TasksService,
    pub routines: RoutinesService,
    pub goals: GoalsService,
    pub trackers: TrackerEntries,
    pub notebooks: NotebooksService,
}

/// The template service. Cheap to clone.
#[derive(Clone)]
pub struct TemplatesService {
    pub pool: PgPool,
    pub clock: SharedClock,
    pub permissions: PermissionService<ItemsAccessContext>,
    pub items: ItemsService,
    pub friendships: Friendships,
    pub identity: identity::IdentityService,
    pub modules: Modules,
}

#[derive(sqlx::FromRow)]
struct Row {
    id: Uuid,
    owner_id: Uuid,
    title: String,
    description: Option<String>,
    body: Json<TemplateBody>,
    visibility: String,
    package_key: Option<String>,
}

const COLUMNS: &str = "id, owner_id, title, description, body, visibility, package_key";

impl Row {
    fn into_template(self, source: TemplateSource, author: Option<String>) -> Template {
        // ŞB1: one saved before as a task, routine, tracker or notebook reads as a goal template.
        let body = as_goal(self.body.0, &self.title);
        Template {
            id: self.id,
            kind: body.kind(),
            title: self.title,
            description: self.description,
            body,
            visibility: TemplateVisibility::parse(&self.visibility)
                .unwrap_or(TemplateVisibility::Private),
            source,
            author,
            package: self.package_key,
        }
    }
}

impl TemplatesService {
    async fn row(&self, id: Uuid) -> Result<Option<Row>, AppError> {
        sqlx::query_as::<_, Row>(sqlx::AssertSqlSafe(format!(
            "SELECT {COLUMNS} FROM templates WHERE id = $1"
        )))
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(internal)
    }

    /// A stored template as `actor` sees it; `None` when they cannot (V9).
    async fn visible(&self, actor: Uuid, row: Row) -> Result<Option<Template>, AppError> {
        if row.owner_id == actor {
            return Ok(Some(row.into_template(TemplateSource::Mine, None)));
        }
        if row.visibility != TemplateVisibility::Friends.as_str()
            || !self.friendships.may_share(row.owner_id, actor).await?
        {
            return Ok(None);
        }
        let author = self
            .friendships
            .friends(actor)
            .await?
            .into_iter()
            .find(|f| f.user_id == row.owner_id)
            .map(|f| f.display_name);
        Ok(Some(row.into_template(TemplateSource::Friend, author)))
    }

    /// The gallery: system templates, then the caller's own, then their friends' shared ones,
    /// filtered by kind and text (T7.3.3).
    ///
    /// # Errors
    /// [`AppError::Internal`].
    pub async fn list(&self, actor: Uuid, query: TemplateQuery) -> Result<Vec<Template>, AppError> {
        let mut out: Vec<Template> = system::all();
        let own = sqlx::query_as::<_, Row>(sqlx::AssertSqlSafe(format!(
            "SELECT {COLUMNS} FROM templates WHERE owner_id = $1 \
             ORDER BY updated_at DESC, id LIMIT $2"
        )))
        .bind(actor)
        .bind(LIST_LIMIT)
        .fetch_all(&self.pool)
        .await
        .map_err(internal)?;
        out.extend(
            own.into_iter()
                .map(|r| r.into_template(TemplateSource::Mine, None)),
        );
        let friends: HashMap<Uuid, String> = self
            .friendships
            .friends(actor)
            .await?
            .into_iter()
            .map(|f| (f.user_id, f.display_name))
            .collect();
        if !friends.is_empty() {
            let ids: Vec<Uuid> = friends.keys().copied().collect();
            let shared = sqlx::query_as::<_, Row>(sqlx::AssertSqlSafe(format!(
                "SELECT {COLUMNS} FROM templates WHERE owner_id = ANY($1) AND visibility = $2 \
                 ORDER BY updated_at DESC, id LIMIT $3"
            )))
            .bind(&ids)
            .bind(TemplateVisibility::Friends.as_str())
            .bind(LIST_LIMIT)
            .fetch_all(&self.pool)
            .await
            .map_err(internal)?;
            for row in shared {
                // `friends` leaves out blocked people; check again in case of a race.
                if self.friendships.may_share(row.owner_id, actor).await? {
                    let author = friends.get(&row.owner_id).cloned();
                    out.push(row.into_template(TemplateSource::Friend, author));
                }
            }
        }
        out.retain(|t| matches(t, &query));
        Ok(out)
    }

    /// One template the caller can see.
    ///
    /// # Errors
    /// [`AppError::NotFound`] when it does not exist or the caller cannot see it (V9);
    /// [`AppError::Internal`].
    pub async fn get(&self, actor: Uuid, id: Uuid) -> Result<Template, AppError> {
        if let Some(t) = system::find(id) {
            return Ok(t);
        }
        let row = self.row(id).await?.ok_or(AppError::NotFound)?;
        self.visible(actor, row).await?.ok_or(AppError::NotFound)
    }

    /// The structure of a goal the caller may edit, with what is linked to it that they may
    /// edit too (ŞB2), as a template body.
    async fn body_of(&self, actor: Uuid, item: &items::Item) -> Result<TemplateBody, AppError> {
        if TemplateKind::of_item(&item.kind) != Some(TemplateKind::Goal) {
            return Err(invalid(
                "item_id",
                FieldErrorCode::Invalid,
                "only a goal can become a template",
            ));
        }
        let m = &self.modules;
        let goal = m.goals.goal(actor, item.id).await?;
        let start = goal.start_date;
        let (mut tasks, mut routines, mut trackers, mut pages) =
            (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for link in &goal.links {
            let id = link.item.id;
            // As with the goal itself, only what the caller may edit goes into their template.
            if !self
                .permissions
                .check(&self.pool, actor, id, Perms::EDIT)
                .await
                .map_err(internal)?
            {
                continue;
            }
            let Some(title) = clean_titles([link.item.title.as_str()]).pop() else {
                continue;
            };
            match link.item.kind.as_str() {
                "task" if tasks.len() < MAX_PARTS => {
                    let task = m.tasks.task(actor, id).await?;
                    let mut subtasks = task.subtasks;
                    subtasks.sort_by_key(|s| s.position);
                    tasks.push(TemplateTask {
                        title,
                        subtasks: clean_titles(subtasks.iter().map(|s| s.title.as_str())),
                        start_day: task.start_date.map(|d| day_of(start, d)),
                        due_day: task.due_date.map(|d| day_of(start, d)),
                    });
                }
                "routine" if routines.len() < MAX_PARTS => {
                    let routine = m.routines.routine(actor, id).await?;
                    let Some(plan) = routine
                        .versions
                        .iter()
                        .find(|v| v.valid_to.is_none())
                        .or_else(|| routine.versions.last())
                    else {
                        continue;
                    };
                    routines.push(TemplateRoutine {
                        title,
                        rrule: plan.rrule.clone(),
                        daily_target: plan.daily_target,
                        reminder_times: routine.reminder_times,
                        completion_mode: routine.completion_mode,
                        start_day: day_of(start, routine.start_date),
                    });
                }
                "tracker" if trackers.len() < MAX_PARTS => {
                    let tracker = m.trackers.tracker(actor, id).await?;
                    let start_day = match tracker.period {
                        tracking::Period::Range { start: from, .. } => day_of(start, from),
                        _ => 0,
                    };
                    trackers.push(TemplateTracker {
                        title,
                        unit: tracker.unit,
                        target_value: tracker.target_value,
                        period: template_period(tracker.period),
                        aggregation: tracker.aggregation,
                        direction: tracker.direction,
                        start_day,
                    });
                }
                "page" if pages.len() < MAX_PARTS => pages.push(title),
                _ => {}
            }
        }
        Ok(TemplateBody::Goal {
            duration_days: span_days(Some(goal.start_date), Some(goal.end_date)).unwrap_or(0),
            tasks,
            routines,
            trackers,
            pages,
        })
    }

    /// Makes a template from a goal the caller may edit ("Bu hedefi şablon olarak kaydet",
    /// ŞB2). Only its structure is kept (see [`crate::model`]).
    ///
    /// # Errors
    /// [`AppError::NotFound`] for an object the caller cannot see (V9), [`AppError::Forbidden`]
    /// for one they cannot edit; [`AppError::Validation`] for a bad title, description or
    /// visibility, or an object that is not a goal (ŞB1); [`AppError::Internal`].
    pub async fn create(
        &self,
        actor: Uuid,
        request: CreateTemplateRequest,
    ) -> Result<Template, AppError> {
        let item = self.items.get(actor, request.item_id).await?;
        self.permissions
            .require(&self.pool, actor, item.id, Perms::EDIT)
            .await?;
        let visibility = request.visibility.unwrap_or_default();
        check_visibility(visibility)?;
        let (title, description) = check_text(
            request.title.as_deref().unwrap_or(&item.title),
            request
                .description
                .as_deref()
                .or(item.description.as_deref()),
        )?;
        let body = self.body_of(actor, &item).await?;
        let now = self.clock.now();
        let id = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO templates \
             (id, owner_id, kind, title, description, body, visibility, created_at, updated_at) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $8)",
        )
        .bind(id)
        .bind(actor)
        .bind(body.kind().as_str())
        .bind(&title)
        .bind(&description)
        .bind(Json(&body))
        .bind(visibility.as_str())
        .bind(now)
        .execute(&self.pool)
        .await
        .map_err(internal)?;
        Ok(Template {
            id,
            kind: body.kind(),
            title,
            description,
            body,
            visibility,
            source: TemplateSource::Mine,
            author: None,
            package: None,
        })
    }

    /// The caller's own template, or the right error for someone else's (V9).
    async fn own(&self, actor: Uuid, id: Uuid) -> Result<Row, AppError> {
        if system::find(id).is_some() {
            return Err(AppError::Forbidden);
        }
        let row = self.row(id).await?.ok_or(AppError::NotFound)?;
        if row.owner_id == actor {
            return Ok(row);
        }
        let seen = self.visible(actor, row).await?.is_some();
        Err(if seen {
            AppError::Forbidden
        } else {
            AppError::NotFound
        })
    }

    /// Renames, redescribes or reshares one of the caller's templates.
    ///
    /// # Errors
    /// [`AppError::NotFound`] when the caller cannot see it, [`AppError::Forbidden`] when it is
    /// not theirs; [`AppError::Validation`]; [`AppError::Internal`].
    pub async fn update(
        &self,
        actor: Uuid,
        id: Uuid,
        request: UpdateTemplateRequest,
    ) -> Result<Template, AppError> {
        let row = self.own(actor, id).await?;
        if let Some(v) = request.visibility {
            check_visibility(v)?;
        }
        let description = match request.description.as_deref() {
            Some(d) => Some(d),
            None => row.description.as_deref(),
        };
        let (title, description) =
            check_text(request.title.as_deref().unwrap_or(&row.title), description)?;
        let visibility = request
            .visibility
            .map_or(row.visibility.clone(), |v| v.as_str().to_owned());
        let now: DateTime<Utc> = self.clock.now();
        let row = sqlx::query_as::<_, Row>(sqlx::AssertSqlSafe(format!(
            "UPDATE templates SET title = $2, description = $3, visibility = $4, updated_at = $5 \
             WHERE id = $1 RETURNING {COLUMNS}"
        )))
        .bind(id)
        .bind(&title)
        .bind(&description)
        .bind(&visibility)
        .bind(now)
        .fetch_one(&self.pool)
        .await
        .map_err(internal)?;
        Ok(row.into_template(TemplateSource::Mine, None))
    }

    /// Deletes one of the caller's templates; objects made from it stay.
    ///
    /// # Errors
    /// As [`Self::update`].
    pub async fn delete(&self, actor: Uuid, id: Uuid) -> Result<(), AppError> {
        self.own(actor, id).await?;
        sqlx::query("DELETE FROM templates WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(internal)?;
        Ok(())
    }

    /// Makes a new goal of the caller's from a template they can see, with its tasks, routines,
    /// trackers and pages, dated from `start_date` and linked to it (ŞB2).
    ///
    /// # Errors
    /// [`AppError::NotFound`] when the caller cannot see the template (V9);
    /// [`AppError::Validation`] for a bad title or time zone, or what the module refuses;
    /// [`AppError::Internal`].
    pub async fn use_template(
        &self,
        actor: Uuid,
        id: Uuid,
        request: UseTemplateRequest,
    ) -> Result<UsedTemplate, AppError> {
        let template = self.get(actor, id).await?;
        let tz = Tz::from_str(&request.timezone)
            .map_err(|_| invalid("timezone", FieldErrorCode::Invalid, "unknown time zone"))?;
        let start: NaiveDate = request
            .start_date
            .unwrap_or_else(|| self.clock.now().with_timezone(&tz).date_naive());
        let (title, _) = check_text(request.title.as_deref().unwrap_or(&template.title), None)?;
        let TemplateBody::Goal {
            duration_days,
            tasks,
            routines,
            trackers,
            pages,
        } = as_goal(template.body, &template.title)
        else {
            return Err(AppError::NotFound);
        };
        let m = &self.modules;
        let goal = m
            .goals
            .create(
                actor,
                CreateGoalRequest {
                    title,
                    description: template.description.clone(),
                    start_date: Some(start),
                    end_date: Some(after(start, duration_days)),
                    team: None,
                },
            )
            .await?
            .item
            .id;
        let day = |n: u16| after(start, n);
        // ŞB2: everything is the caller's own and linked to the new goal.
        let mut made = Vec::new();
        for task in tasks {
            // A task needs a subtask; one kept without any gets its own title.
            let subtasks = if task.subtasks.is_empty() {
                vec![task.title.clone()]
            } else {
                task.subtasks
            }
            .into_iter()
            .map(|title| CreateSubtaskRequest { title })
            .collect();
            let item = m
                .tasks
                .create(
                    actor,
                    CreateTaskRequest {
                        title: task.title,
                        description: None,
                        start_date: task.start_day.map(day),
                        due_date: task.due_day.map(day),
                        subtasks: Some(subtasks),
                        team: None,
                    },
                )
                .await?;
            made.push(item.item.id);
        }
        for routine in routines {
            let item = m
                .routines
                .create(
                    actor,
                    CreateRoutineRequest {
                        title: routine.title,
                        description: None,
                        timezone: request.timezone.clone(),
                        rrule: routine.rrule,
                        daily_target: Some(routine.daily_target),
                        start_date: Some(day(routine.start_day)),
                        end_date: None,
                        reminder_times: Some(routine.reminder_times),
                        completion_mode: Some(routine.completion_mode),
                        rotation: None,
                        team: None,
                    },
                )
                .await?;
            made.push(item.item.id);
        }
        for tracker in trackers {
            let item = m
                .trackers
                .create_tracker(
                    actor,
                    CreateTrackerRequest {
                        title: tracker.title,
                        description: None,
                        unit: tracker.unit,
                        target_value: tracker.target_value,
                        period: dated_period(tracker.period, day(tracker.start_day)),
                        aggregation: tracker.aggregation,
                        direction: tracker.direction,
                        team: None,
                    },
                )
                .await?;
            made.push(item.item.id);
        }
        if !pages.is_empty() {
            let locale = self
                .identity
                .current_user(identity::UserId::from_uuid(actor))
                .await?
                .locale;
            let notebook = m
                .notebooks
                .ensure_default(actor, notebooks::default_title(&locale))
                .await?;
            for title in pages {
                let page = m
                    .notebooks
                    .create_page(actor, notebook, CreatePageRequest { title })
                    .await?;
                made.push(page.item.id);
            }
        }
        for item in made {
            m.goals.link(actor, goal, item).await?;
        }
        Ok(UsedTemplate {
            kind: TemplateKind::Goal,
            item_id: goal,
        })
    }
}

/// The account deletion hook (HS2): a person's templates go with their account. Templates are
/// structure only, so nothing is handed over.
#[derive(Clone)]
pub struct ForgetTemplates(pub PgPool);

impl ForgetTemplates {
    async fn forget(&self, user: Uuid) -> Result<(), AppError> {
        sqlx::query("DELETE FROM templates WHERE owner_id = $1")
            .bind(user)
            .execute(&self.0)
            .await
            .map_err(internal)?;
        Ok(())
    }
}

impl identity::deletion::AccountDeletionHook for ForgetTemplates {
    fn name(&self) -> &'static str {
        "templates"
    }

    fn before_delete(&self, user: Uuid) -> identity::deletion::HookFuture<'_> {
        Box::pin(self.forget(user))
    }
}
