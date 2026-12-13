//! Access endpoints (T1.1.5, ARCHITECTURE §6.5). Authorization goes through
//! [`PermissionService`] only.
//!
//! | Method | Path | Auth | Response |
//! |---|---|---|---|
//! | GET  | `/access/items/{item_id}/explanation` | yes | 200 [`Explanation`]; 404 if the caller cannot access the item (V9, V11) |
//! | POST | `/access/preview` | yes | 200 [`AccessPreview`]; body [`PreviewRequest`]; 404/403 if the caller may not take the action (V4, V5, V7, V12); 422 for a goal link D8 refuses |

use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use axum::extract::{FromRef, Path, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use identity::IdentityService;
use identity::http::Authenticated;
use kernel::{AppError, FieldError, ValidationErrors};
use sqlx::PgPool;
use uuid::Uuid;

pub use contracts::access::{
    AccessPreview, MemberRole, PreviewObject, PreviewPerson, PreviewRequest, PreviewVisibility,
};

use crate::compute::TeamVisibility;
use crate::model::ObjectType;
use crate::model::{Perms, Relation, RelationTuple};
use crate::permissions::{Explanation, PermissionService, PreviewItem};
use crate::recompute::AccessContext;

/// What the preview shows of an item: its kind and title (V7, T7.7.4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemLabel {
    pub kind: String,
    pub title: String,
}

/// The labels of items as `actor` sees them.
pub type LabelsFuture<'a> =
    Pin<Box<dyn Future<Output = Result<HashMap<Uuid, ItemLabel>, AppError>> + Send + 'a>>;

/// Names items for the preview. The access module does not read item tables (ADR-0007): the
/// items module answers, and leaves out every item `actor` cannot view (V9).
pub trait ItemLabels: Send + Sync {
    fn labels<'a>(&'a self, actor: Uuid, ids: &'a [Uuid]) -> LabelsFuture<'a>;
}

/// State of the access routes.
pub struct AccessHttpState<C> {
    pub permissions: PermissionService<C>,
    pub identity: IdentityService,
    pub pool: PgPool,
    pub labels: Arc<dyn ItemLabels>,
}

impl<C> Clone for AccessHttpState<C> {
    fn clone(&self) -> Self {
        Self {
            permissions: self.permissions.clone(),
            identity: self.identity.clone(),
            pool: self.pool.clone(),
            labels: self.labels.clone(),
        }
    }
}

impl<C> FromRef<AccessHttpState<C>> for IdentityService {
    fn from_ref(state: &AccessHttpState<C>) -> Self {
        state.identity.clone()
    }
}

const fn relation_of(role: MemberRole) -> Relation {
    match role {
        MemberRole::Assignee => Relation::Assignee,
        MemberRole::Watcher => Relation::Watcher,
        MemberRole::Editor => Relation::Editor,
        MemberRole::Viewer => Relation::Viewer,
    }
}

const fn mode_of(visibility: PreviewVisibility) -> TeamVisibility {
    match visibility {
        PreviewVisibility::All => TeamVisibility::All,
        PreviewVisibility::Assignees => TeamVisibility::Assignees,
    }
}

/// `ids` by name, sorted as [`preview_people`] sorts them.
async fn named_people<C: AccessContext>(
    state: &AccessHttpState<C>,
    ids: &[Uuid],
) -> Result<Vec<PreviewPerson>, AppError> {
    let names = state.identity.display_names(ids).await?;
    Ok(preview_people(ids.iter().copied(), &names))
}

/// One entry per person, sorted by name (unknown names last), then id.
fn preview_people(
    ids: impl IntoIterator<Item = Uuid>,
    names: &std::collections::HashMap<Uuid, String>,
) -> Vec<PreviewPerson> {
    let ids: std::collections::BTreeSet<Uuid> = ids.into_iter().collect();
    let mut people: Vec<PreviewPerson> = ids
        .into_iter()
        .map(|id| PreviewPerson {
            id,
            display_name: names.get(&id).cloned(),
        })
        .collect();
    people.sort_by(|a, b| {
        (a.display_name.is_none(), &a.display_name, a.id).cmp(&(
            b.display_name.is_none(),
            &b.display_name,
            b.id,
        ))
    });
    people
}

/// The access routes.
pub fn router<C: AccessContext>(state: AccessHttpState<C>) -> Router {
    Router::new()
        .route("/access/items/{item_id}/explanation", get(explanation::<C>))
        .route("/access/preview", post(preview::<C>))
        .with_state(state)
}

fn internal(err: sqlx::Error) -> AppError {
    AppError::Internal(Box::new(err))
}

async fn explanation<C: AccessContext>(
    State(state): State<AccessHttpState<C>>,
    Authenticated(auth): Authenticated,
    Path(item_id): Path<Uuid>,
) -> Result<Json<Explanation>, AppError> {
    state
        .permissions
        .explain(&state.pool, auth.user_id.as_uuid(), item_id)
        .await
        .map_err(internal)?
        .map(Json)
        .ok_or(AppError::NotFound)
}

async fn preview<C: AccessContext>(
    State(state): State<AccessHttpState<C>>,
    Authenticated(auth): Authenticated,
    Json(request): Json<PreviewRequest>,
) -> Result<Json<AccessPreview>, AppError> {
    let actor = auth.user_id.as_uuid();
    let permissions = &state.permissions;
    // The caller chose this id, and V1 is not checked here: answering with the name would let
    // anyone with SHARE look up a stranger's name by id. The client already knows whom it picked.
    let invited = match request {
        PreviewRequest::AddMember { user_id, .. } => Some(user_id),
        PreviewRequest::Link { .. }
        | PreviewRequest::GoalLink { .. }
        | PreviewRequest::SetVisibility { .. }
        | PreviewRequest::MovePage { .. } => None,
    };
    let mut conn = state.pool.acquire().await.map_err(internal)?;
    let tuple = match request {
        PreviewRequest::MovePage {
            page_id,
            notebook_id,
        } => {
            permissions
                .require(&state.pool, actor, page_id, Perms::VIEW)
                .await?;
            permissions
                .require(&state.pool, actor, notebook_id, Perms::VIEW)
                .await?;
            // V6: only the owner may delete the page, and only the owner's move changes access.
            let owner = permissions
                .check(&state.pool, actor, page_id, Perms::DELETE)
                .await
                .map_err(internal)?;
            let current = crate::repo::relations_of_object(&mut *conn, ObjectType::Item, page_id)
                .await
                .map_err(internal)?
                .into_iter()
                .find(|tuple| tuple.relation() == Relation::InNotebook)
                .map(|tuple| tuple.subject_id());
            let (gained, lost) = match current {
                Some(from) if owner => permissions
                    .preview_move(&mut conn, page_id, from, notebook_id)
                    .await
                    .map_err(internal)?,
                _ => (Vec::new(), Vec::new()),
            };
            let mut preview = answer(&state, actor, gained, None, None).await?.0;
            let losing = answer(&state, actor, lost, None, None).await?.0;
            preview.losing = losing.items;
            preview.losing_people = losing.people;
            return Ok(Json(preview));
        }
        PreviewRequest::SetVisibility {
            item_id,
            visibility,
        } => {
            // V12: changing the mode needs MANAGE, as `PUT /items/{id}/visibility` does.
            permissions
                .require(&state.pool, actor, item_id, Perms::MANAGE)
                .await?;
            let items = permissions
                .preview_visibility(&mut conn, item_id, mode_of(visibility))
                .await
                .map_err(internal)?;
            return answer(&state, actor, items, None, invited).await;
        }
        PreviewRequest::GoalLink { goal_id, item_id } => {
            // As `PUT /goals/{id}/links/{item_id}`: EDIT on the goal, the item visible (V9).
            permissions
                .require(&state.pool, actor, goal_id, Perms::EDIT)
                .await?;
            permissions
                .require(&state.pool, actor, item_id, Perms::VIEW)
                .await?;
            let items = permissions
                .preview_goal_link(&mut conn, actor, goal_id, item_id)
                .await
                .map_err(internal)?
                .map_err(|refusal| {
                    AppError::from(ValidationErrors::from(FieldError::new(
                        "item_id",
                        refusal.code(),
                        refusal.message(),
                    )))
                })?;
            return answer(&state, actor, items, None, invited).await;
        }
        PreviewRequest::Link { page_id, item_id } => {
            // V4: only someone who may link the page, and only to an item they can see.
            permissions
                .require(&state.pool, actor, page_id, Perms::LINK)
                .await?;
            permissions
                .require(&state.pool, actor, item_id, Perms::VIEW)
                .await?;
            let tuple = RelationTuple::new(page_id, Relation::LinkedTo, item_id);
            let items = permissions
                .preview(&mut conn, tuple)
                .await
                .map_err(internal)?;
            let blind = permissions
                .link_blind_viewers(&mut conn, page_id, item_id)
                .await
                .map_err(internal)?;
            let mut preview = answer(&state, actor, items, None, None).await?.0;
            preview.not_seeing = named_people(&state, &blind).await?;
            return Ok(Json(preview));
        }
        PreviewRequest::AddMember {
            item_id,
            user_id,
            role,
        } => {
            // V5: adding members needs SHARE.
            permissions
                .require(&state.pool, actor, item_id, Perms::SHARE)
                .await?;
            RelationTuple::new(item_id, relation_of(role), user_id)
        }
    };
    let items = permissions
        .preview(&mut conn, tuple)
        .await
        .map_err(internal)?;
    let subject = match request {
        PreviewRequest::AddMember { item_id, .. } => Some(item_id),
        PreviewRequest::Link { .. }
        | PreviewRequest::GoalLink { .. }
        | PreviewRequest::SetVisibility { .. }
        | PreviewRequest::MovePage { .. } => None,
    };
    answer(&state, actor, items, subject, invited).await
}

/// Names the people who would gain access, except the one the caller picked (see `preview`).
/// `subject` (the item a member is added to) is left out: that is what the action is for. Items
/// the caller cannot view are left out too (V9).
async fn answer<C: AccessContext>(
    state: &AccessHttpState<C>,
    actor: Uuid,
    items: Vec<PreviewItem>,
    subject: Option<Uuid>,
    invited: Option<Uuid>,
) -> Result<Json<AccessPreview>, AppError> {
    let items: Vec<PreviewItem> = items
        .into_iter()
        .filter(|item| Some(item.item_id) != subject)
        .collect();
    let item_ids: Vec<Uuid> = items.iter().map(|item| item.item_id).collect();
    let mut labels = state.labels.labels(actor, &item_ids).await?;
    let items: Vec<PreviewObject> = items
        .into_iter()
        .filter_map(|item| {
            labels.remove(&item.item_id).map(|label| PreviewObject {
                item_id: item.item_id,
                kind: label.kind,
                title: label.title,
                new_viewers: item.new_viewers,
            })
        })
        .collect();
    let ids: Vec<Uuid> = items
        .iter()
        .flat_map(|item| item.new_viewers.iter().copied())
        .filter(|id| Some(*id) != invited)
        .collect();
    let names = state.identity.display_names(&ids).await?;
    let people = preview_people(
        items
            .iter()
            .flat_map(|item| item.new_viewers.iter().copied()),
        &names,
    );
    Ok(Json(AccessPreview {
        items,
        people,
        losing: Vec::new(),
        losing_people: Vec::new(),
        not_seeing: Vec::new(),
    }))
}
