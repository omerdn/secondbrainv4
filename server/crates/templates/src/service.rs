//! The template service: the gallery, making a template from an object, using one (T7.3.3).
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
use notebooks::{CreateNotebookRequest, CreatePageRequest, NotebooksService};
use routines::{CreateRoutineRequest, RoutinesService};
use social::Friendships;
use sqlx::PgPool;
use sqlx::types::Json;
use tasks::{CreateSubtaskRequest, CreateTaskRequest, TasksService};
use tracking::{CreateTrackerRequest, TrackerEntries};
use uuid::Uuid;

use crate::model::{
    CreateTemplateRequest, Template, TemplateBody, TemplateKind, TemplateQuery, TemplateSource,
    TemplateVisibility, UpdateTemplateRequest, UseTemplateRequest, UsedTemplate, after, check_text,
    check_visibility, clean_titles, dated_period, invalid, matches, span_days, template_period,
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
        let body = self.body.0;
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

    /// The structure of an item the caller may edit, as a template body.
    async fn body_of(&self, actor: Uuid, item: &items::Item) -> Result<TemplateBody, AppError> {
        let m = &self.modules;
        let kind = TemplateKind::of_item(&item.kind).ok_or_else(|| {
            invalid(
                "item_id",
                FieldErrorCode::Invalid,
                "this kind of object cannot become a template",
            )
        })?;
        Ok(match kind {
            TemplateKind::Task => {
                let task = m.tasks.task(actor, item.id).await?;
                let mut subtasks = task.subtasks;
                subtasks.sort_by_key(|s| s.position);
                TemplateBody::Task {
                    subtasks: clean_titles(subtasks.iter().map(|s| s.title.as_str())),
                    duration_days: span_days(task.start_date, task.due_date),
                }
            }
            TemplateKind::Routine => {
                let routine = m.routines.routine(actor, item.id).await?;
                let plan = routine
                    .versions
                    .iter()
                    .find(|v| v.valid_to.is_none())
                    .or_else(|| routine.versions.last())
                    .ok_or(AppError::NotFound)?;
                TemplateBody::Routine {
                    rrule: plan.rrule.clone(),
                    daily_target: plan.daily_target,
                    reminder_times: routine.reminder_times,
                    completion_mode: routine.completion_mode,
                }
            }
            TemplateKind::Goal => {
                let goal = m.goals.goal(actor, item.id).await?;
                TemplateBody::Goal {
                    duration_days: span_days(Some(goal.start_date), Some(goal.end_date))
                        .unwrap_or(0),
                }
            }
            TemplateKind::Tracker => {
                let tracker = m.trackers.tracker(actor, item.id).await?;
                TemplateBody::Tracker {
                    unit: tracker.unit,
                    target_value: tracker.target_value,
                    period: template_period(tracker.period),
                    aggregation: tracker.aggregation,
                    direction: tracker.direction,
                }
            }
            TemplateKind::Notebook => {
                let notebook = m.notebooks.notebook(actor, item.id).await?;
                TemplateBody::Notebook {
                    pages: clean_titles(
                        notebook
                            .pages
                            .iter()
                            .filter(|p| p.process_of_item_id.is_none())
                            .map(|p| p.item.title.as_str()),
                    ),
                }
            }
        })
    }

    /// Makes a template from an object the caller may edit. Only its structure is kept (see
    /// [`crate::model`]).
    ///
    /// # Errors
    /// [`AppError::NotFound`] for an object the caller cannot see (V9), [`AppError::Forbidden`]
    /// for one they cannot edit; [`AppError::Validation`] for a bad title, description or
    /// visibility, or a kind that cannot become a template; [`AppError::Internal`].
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

    /// Makes a new object of the caller's from a template they can see.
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
        let description = template.description.clone();
        let m = &self.modules;
        let item_id = match template.body {
            TemplateBody::Task {
                subtasks,
                duration_days,
            } => {
                let subtasks = (!subtasks.is_empty()).then(|| {
                    subtasks
                        .into_iter()
                        .map(|title| CreateSubtaskRequest { title })
                        .collect()
                });
                let (start_date, due_date) = match duration_days {
                    Some(days) => (Some(start), Some(after(start, days))),
                    None => (None, None),
                };
                m.tasks
                    .create(
                        actor,
                        CreateTaskRequest {
                            title,
                            description,
                            start_date,
                            due_date,
                            subtasks,
                            team: None,
                        },
                    )
                    .await?
                    .item
                    .id
            }
            TemplateBody::Routine {
                rrule,
                daily_target,
                reminder_times,
                completion_mode,
            } => {
                m.routines
                    .create(
                        actor,
                        CreateRoutineRequest {
                            title,
                            description,
                            timezone: request.timezone.clone(),
                            rrule,
                            daily_target: Some(daily_target),
                            start_date: Some(start),
                            end_date: None,
                            reminder_times: Some(reminder_times),
                            completion_mode: Some(completion_mode),
                            rotation: None,
                            team: None,
                        },
                    )
                    .await?
                    .item
                    .id
            }
            TemplateBody::Goal { duration_days } => {
                m.goals
                    .create(
                        actor,
                        CreateGoalRequest {
                            title,
                            description,
                            start_date: Some(start),
                            end_date: Some(after(start, duration_days)),
                            team: None,
                        },
                    )
                    .await?
                    .item
                    .id
            }
            TemplateBody::Tracker {
                unit,
                target_value,
                period,
                aggregation,
                direction,
            } => {
                m.trackers
                    .create_tracker(
                        actor,
                        CreateTrackerRequest {
                            title,
                            description,
                            unit,
                            target_value,
                            period: dated_period(period, start),
                            aggregation,
                            direction,
                            team: None,
                        },
                    )
                    .await?
                    .item
                    .id
            }
            TemplateBody::Notebook { pages } => {
                let notebook = m
                    .notebooks
                    .create(actor, CreateNotebookRequest { title, description })
                    .await?
                    .item
                    .id;
                for title in pages {
                    m.notebooks
                        .create_page(actor, notebook, CreatePageRequest { title })
                        .await?;
                }
                notebook
            }
        };
        Ok(UsedTemplate {
            kind: template.kind,
            item_id,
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
