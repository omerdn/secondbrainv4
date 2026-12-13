//! `NotebooksService`: notebooks and pages (PRD Y1, Y2, Y5, T2.5.1). Authorization goes through
//! `access::PermissionService`; items come from `ItemsService` (ADR-0007). A page's access comes
//! from its notebook through the `in_notebook` relation, so a page is visible to exactly those who
//! can see the notebook, plus any links later (V2).

use access::{AccessEngine, PermissionService, Perms, Relation, RelationTuple};
use items::Validate as _;
use items::{CreateItemRequest, ItemsAccessContext, ItemsService, Owner};
use kernel::{AppError, SharedClock};
use sqlx::PgPool;
use uuid::Uuid;

use base64::Engine;

use crate::collab::Collab;
use crate::model::{
    CreateNotebookRequest, CreatePageRequest, CreateTeamNotebookRequest, MovePageRequest, Notebook,
    NotebookSummary, Page, PageVersion, PageVersionContent, TEAM_NOTEBOOK_MAX_PEOPLE, preview,
};
use crate::repo::{self, NotebookRow, PageRow, VersionRow};
use crate::snapshots;

/// Versions one history request returns.
const VERSIONS_PAGE: i64 = 50;

fn listed(row: VersionRow) -> PageVersion {
    PageVersion {
        version: row.version,
        created_at: row.created_at,
        preview: preview(&row.plain_text),
    }
}

fn internal(err: impl std::error::Error + Send + Sync + 'static) -> AppError {
    AppError::Internal(Box::new(err))
}

/// Shared handle; cheap to clone.
#[derive(Clone)]
pub struct NotebooksService {
    pub(crate) pool: PgPool,
    clock: SharedClock,
    access: AccessEngine<ItemsAccessContext>,
    pub(crate) permissions: PermissionService<ItemsAccessContext>,
    items: ItemsService,
}

impl NotebooksService {
    #[must_use]
    pub fn new(
        pool: PgPool,
        clock: SharedClock,
        access: AccessEngine<ItemsAccessContext>,
        items: ItemsService,
    ) -> Self {
        let permissions = access.permissions();
        Self {
            pool,
            clock,
            access,
            permissions,
            items,
        }
    }

    /// The caller's default notebook, created the first time it is asked for (T2.5.1). Concurrent
    /// first calls create exactly one.
    ///
    /// # Errors
    /// [`AppError::Internal`].
    pub async fn ensure_default(&self, actor: Uuid, title: &str) -> Result<Uuid, AppError> {
        if let Some(id) = repo::default_of(&self.pool, actor)
            .await
            .map_err(internal)?
        {
            return Ok(id);
        }
        let mut tx = self.pool.begin().await.map_err(internal)?;
        repo::lock_user(&mut tx, actor).await.map_err(internal)?;
        if let Some(id) = repo::default_of(&mut *tx, actor).await.map_err(internal)? {
            return Ok(id);
        }
        let new = CreateItemRequest {
            kind: "notebook".into(),
            title: title.into(),
            description: None,
        }
        .validate()?;
        let item = self.items.create_in(&mut tx, actor, new).await?;
        let row = NotebookRow {
            item_id: item.id,
            default_for: Some(actor),
        };
        repo::insert_notebook(&mut tx, row, self.clock.now())
            .await
            .map_err(internal)?;
        tx.commit().await.map_err(internal)?;
        Ok(item.id)
    }

    /// Creates another personal notebook (Y1).
    ///
    /// # Errors
    /// [`AppError::Validation`] or [`AppError::Internal`].
    pub async fn create(
        &self,
        actor: Uuid,
        request: CreateNotebookRequest,
    ) -> Result<Notebook, AppError> {
        let new = CreateItemRequest {
            kind: "notebook".into(),
            title: request.title,
            description: request.description,
        }
        .validate()?;
        let mut tx = self.pool.begin().await.map_err(internal)?;
        let item = self.items.create_in(&mut tx, actor, new).await?;
        let row = NotebookRow {
            item_id: item.id,
            default_for: None,
        };
        repo::insert_notebook(&mut tx, row, self.clock.now())
            .await
            .map_err(internal)?;
        tx.commit().await.map_err(internal)?;
        self.notebook(actor, item.id).await
    }

    /// Creates a notebook owned by `team` (Y2): for the whole team, or for the chosen editors and
    /// viewers and managers and above. The caller's role needs "create notebooks" (TK3); the
    /// chosen people join directly, as in-team assignments do (TK2).
    ///
    /// # Errors
    /// [`AppError::NotFound`] for a team the caller is not an active member of,
    /// [`AppError::Forbidden`] without the right, [`AppError::Validation`] for a bad title, too
    /// many people or someone outside the team, or [`AppError::Internal`].
    pub async fn create_for_team(
        &self,
        actor: Uuid,
        team: Uuid,
        request: CreateTeamNotebookRequest,
    ) -> Result<Notebook, AppError> {
        let item = CreateItemRequest {
            kind: "notebook".into(),
            title: request.title,
            description: request.description,
        }
        .validate()?;
        let editors = items::unique_people(request.editors, &[]);
        let viewers = items::unique_people(request.viewers, &editors);
        if editors.len() + viewers.len() > TEAM_NOTEBOOK_MAX_PEOPLE {
            return Err(kernel::ValidationErrors::from(kernel::FieldError::new(
                "editors",
                kernel::FieldErrorCode::Invalid,
                "too many people",
            ))
            .into());
        }
        let new = items::NewTeamItem {
            item,
            visibility: request.visibility.unwrap_or_default(),
            assignees: Vec::new(),
            watchers: Vec::new(),
            editors,
            viewers,
        };
        let mut tx = self.pool.begin().await.map_err(internal)?;
        let item = self
            .items
            .create_team_item_in(&mut tx, actor, team, new)
            .await?;
        let row = NotebookRow {
            item_id: item.id,
            default_for: None,
        };
        repo::insert_notebook(&mut tx, row, self.clock.now())
            .await
            .map_err(internal)?;
        tx.commit().await.map_err(internal)?;
        self.notebook(actor, item.id).await
    }

    /// Notebooks the caller can see and that are not in the trash; the default one first.
    ///
    /// # Errors
    /// [`AppError::Internal`].
    pub async fn notebooks(&self, actor: Uuid) -> Result<Vec<NotebookSummary>, AppError> {
        let visible = self
            .permissions
            .list_accessible(&self.pool, actor, Perms::VIEW)
            .await
            .map_err(internal)?;
        let rows = repo::notebooks_among(&self.pool, &visible)
            .await
            .map_err(internal)?;
        let ids: Vec<Uuid> = rows.iter().map(|row| row.item_id).collect();
        let items = self.items.visible_items(actor, &ids).await?;
        let mut summaries = Vec::with_capacity(rows.len());
        for (row, id) in rows.into_iter().zip(ids) {
            let Some(item) = items.iter().find(|item| item.id == id) else {
                continue;
            };
            if item.deleted_at.is_some() {
                continue;
            }
            summaries.push(NotebookSummary {
                item: item.clone(),
                is_default: row.default_for.is_some(),
                shared: self.items.has_members(id).await?,
            });
        }
        Ok(summaries)
    }

    /// A notebook with the pages the caller can see (VIEW).
    ///
    /// # Errors
    /// [`AppError::NotFound`] if it is not visible or not a notebook, or [`AppError::Internal`].
    pub async fn notebook(&self, actor: Uuid, id: Uuid) -> Result<Notebook, AppError> {
        let item = self.items.get(actor, id).await?;
        let row = repo::get_notebook(&self.pool, id)
            .await
            .map_err(internal)?
            .ok_or(AppError::NotFound)?;
        let mut rows: Vec<(PageRow, Option<Uuid>)> = repo::pages_of(&self.pool, id)
            .await
            .map_err(internal)?
            .into_iter()
            .map(|row| (row, None))
            .collect();
        // Pages shared with the caller that show here (Y7).
        for (row, home) in self.shared_pages(actor).await? {
            if home == id && rows.iter().all(|(listed, _)| listed.item_id != row.item_id) {
                rows.push((row, Some(home)));
            }
        }
        let ids: Vec<Uuid> = rows.iter().map(|(row, _)| row.item_id).collect();
        let items = self.items.visible_items(actor, &ids).await?;
        let pages = rows
            .into_iter()
            .filter_map(|(row, placed_in)| {
                let item = items.iter().find(|item| item.id == row.item_id)?.clone();
                item.deleted_at.is_none().then_some(Page {
                    item,
                    notebook_id: row.notebook_id,
                    process_of_item_id: row.process_of_item_id,
                    placed_in,
                })
            })
            .collect();
        Ok(Notebook {
            item,
            is_default: row.default_for.is_some(),
            pages,
        })
    }

    /// Adds a page to a notebook (EDIT on the notebook). The page belongs to the notebook's owner,
    /// whoever creates it (Y5), and its access follows the notebook.
    ///
    /// # Errors
    /// [`AppError::NotFound`], [`AppError::Forbidden`], [`AppError::Validation`],
    /// [`AppError::Conflict`] for a notebook in the trash, or [`AppError::Internal`].
    pub async fn create_page(
        &self,
        actor: Uuid,
        notebook: Uuid,
        request: CreatePageRequest,
    ) -> Result<Page, AppError> {
        self.permissions
            .require(&self.pool, actor, notebook, Perms::EDIT)
            .await?;
        let notebook_item = self.items.get(actor, notebook).await?;
        repo::get_notebook(&self.pool, notebook)
            .await
            .map_err(internal)?
            .ok_or(AppError::NotFound)?;
        if notebook_item.deleted_at.is_some() {
            return Err(AppError::Conflict(
                "the item is in the trash; restore it first".into(),
            ));
        }
        let new = CreateItemRequest {
            kind: "page".into(),
            title: request.title,
            description: None,
        }
        .validate()?;
        let mut tx = self.pool.begin().await.map_err(internal)?;
        // Y5: the page belongs to the notebook's owner, a person or a team.
        let item = match notebook_item.owner {
            Owner::User { user_id: owner } => {
                self.items
                    .create_owned_in(&mut tx, actor, owner, new)
                    .await?
            }
            Owner::Team { team_id } => {
                self.items
                    .create_team_page_in(&mut tx, actor, team_id, new)
                    .await?
            }
        };
        let row = PageRow {
            item_id: item.id,
            notebook_id: notebook,
            process_of_item_id: None,
        };
        repo::insert_page(&mut tx, row, self.clock.now())
            .await
            .map_err(internal)?;
        self.access
            .grant(
                &mut tx,
                RelationTuple::new(item.id, Relation::InNotebook, notebook),
            )
            .await
            .map_err(internal)?;
        tx.commit().await.map_err(internal)?;
        self.page(actor, item.id).await
    }

    /// Creates the process page of `item` in `notebook` of `owner` (S1, S2) unless it has one,
    /// and returns it. No permission check: callers check access to the item first. Concurrent
    /// calls create exactly one.
    ///
    /// # Errors
    /// [`AppError::Validation`] for a bad title, or [`AppError::Internal`].
    pub(crate) async fn create_process_page(
        &self,
        (actor, owner): (Uuid, Uuid),
        notebook: Uuid,
        item: Uuid,
        title: String,
    ) -> Result<Uuid, AppError> {
        let mut tx = self.pool.begin().await.map_err(internal)?;
        repo::lock_process_page(&mut tx, item)
            .await
            .map_err(internal)?;
        if let Some(page) = repo::process_page_of(&mut *tx, item)
            .await
            .map_err(internal)?
        {
            return Ok(page);
        }
        let new = CreateItemRequest {
            kind: "page".into(),
            title,
            description: None,
        }
        .validate()?;
        let page = self
            .items
            .create_owned_in(&mut tx, actor, owner, new)
            .await?;
        let row = PageRow {
            item_id: page.id,
            notebook_id: notebook,
            process_of_item_id: Some(item),
        };
        repo::insert_page(&mut tx, row, self.clock.now())
            .await
            .map_err(internal)?;
        self.access
            .grant(
                &mut tx,
                RelationTuple::new(page.id, Relation::InNotebook, notebook),
            )
            .await
            .map_err(internal)?;
        tx.commit().await.map_err(internal)?;
        Ok(page.id)
    }

    /// A page (VIEW).
    ///
    /// # Errors
    /// [`AppError::NotFound`] or [`AppError::Internal`].
    pub async fn page(&self, actor: Uuid, id: Uuid) -> Result<Page, AppError> {
        let item = self.items.get(actor, id).await?;
        let row = repo::get_page(&self.pool, id)
            .await
            .map_err(internal)?
            .ok_or(AppError::NotFound)?;
        let placed_in = self
            .shared_pages(actor)
            .await?
            .into_iter()
            .find(|(shared, _)| shared.item_id == id)
            .map(|(_, home)| home);
        Ok(Page {
            item,
            notebook_id: row.notebook_id,
            process_of_item_id: row.process_of_item_id,
            placed_in,
        })
    }

    /// Pages shared with `actor` in their own right whose notebook they cannot see, each with the
    /// notebook of theirs it shows in: their placement while that notebook is theirs and not in
    /// the trash, otherwise their default notebook (Y7). Visibility of the page itself is the
    /// caller's to check.
    async fn shared_pages(&self, actor: Uuid) -> Result<Vec<(PageRow, Uuid)>, AppError> {
        let mut conn = self.pool.acquire().await.map_err(internal)?;
        let direct = self
            .permissions
            .direct_memberships(&mut conn, actor)
            .await
            .map_err(internal)?;
        drop(conn);
        let rows = repo::pages_among(&self.pool, &direct)
            .await
            .map_err(internal)?;
        if rows.is_empty() {
            return Ok(Vec::new());
        }
        let Some(default) = repo::default_of(&self.pool, actor)
            .await
            .map_err(internal)?
        else {
            return Ok(Vec::new());
        };
        let placements: std::collections::HashMap<Uuid, Uuid> =
            repo::placements_of(&self.pool, actor)
                .await
                .map_err(internal)?
                .into_iter()
                .collect();
        let targets: Vec<Uuid> = placements.values().copied().collect();
        // Placements hold only while the notebook is still the caller's, private and not in
        // the trash: a page shared with them never sits where others might think it is shared.
        let mut usable = Vec::new();
        for item in self.items.visible_items(actor, &targets).await? {
            if item.deleted_at.is_none()
                && item.owner == (Owner::User { user_id: actor })
                && !self.items.has_members(item.id).await?
            {
                usable.push(item.id);
            }
        }
        let mut shared = Vec::new();
        for row in rows {
            let sees_notebook = self
                .permissions
                .check(&self.pool, actor, row.notebook_id, Perms::VIEW)
                .await
                .map_err(internal)?;
            if sees_notebook {
                continue;
            }
            let home = placements
                .get(&row.item_id)
                .copied()
                .filter(|notebook| usable.contains(notebook))
                .unwrap_or(default);
            shared.push((row, home));
        }
        Ok(shared)
    }

    /// Moves a page to `request.notebook_id` (Y8). The page's owner moves the page itself, among
    /// the notebooks of the page's owner: whoever can see the new notebook gains access, whoever
    /// saw it only through the old one loses it (V8, V10); the client warns first (V7). Anyone
    /// else the page was shared with moves only where it shows for them, among their own
    /// notebooks that nobody else is in: that opens nothing to anyone (Y7).
    ///
    /// # Errors
    /// [`AppError::NotFound`] if the page or notebook is not visible, [`AppError::Validation`]
    /// for something that is not a notebook or belongs to someone else, [`AppError::Forbidden`]
    /// for a move the caller may not make, [`AppError::Conflict`] for a notebook in the trash,
    /// or [`AppError::Internal`].
    pub async fn move_page(
        &self,
        actor: Uuid,
        id: Uuid,
        request: MovePageRequest,
    ) -> Result<Page, AppError> {
        let page = self.items.get(actor, id).await?;
        let row = repo::get_page(&self.pool, id)
            .await
            .map_err(internal)?
            .ok_or(AppError::NotFound)?;
        let target_id = request.notebook_id;
        let target = self.items.get(actor, target_id).await?;
        let invalid = |message: &str| -> AppError {
            kernel::ValidationErrors::from(kernel::FieldError::new(
                "notebook_id",
                kernel::FieldErrorCode::Invalid,
                message,
            ))
            .into()
        };
        let target_row = repo::get_notebook(&self.pool, target_id)
            .await
            .map_err(internal)?
            .ok_or_else(|| invalid("not a notebook"))?;
        if target.deleted_at.is_some() {
            return Err(AppError::Conflict("the notebook is in the trash".into()));
        }
        let owns_page = self
            .permissions
            .check(&self.pool, actor, id, Perms::DELETE)
            .await
            .map_err(internal)?;
        if owns_page {
            if target.owner != page.owner {
                return Err(invalid("a page moves only among its owner's notebooks"));
            }
            self.permissions
                .require(&self.pool, actor, target_id, Perms::DELETE)
                .await?;
            if row.notebook_id != target_id {
                let mut tx = self.pool.begin().await.map_err(internal)?;
                repo::set_page_notebook(&mut tx, id, target_id, self.clock.now())
                    .await
                    .map_err(internal)?;
                self.access
                    .grant(
                        &mut tx,
                        RelationTuple::new(id, Relation::InNotebook, target_id),
                    )
                    .await
                    .map_err(internal)?;
                self.access
                    .revoke(
                        &mut tx,
                        RelationTuple::new(id, Relation::InNotebook, row.notebook_id),
                    )
                    .await
                    .map_err(internal)?;
                tx.commit().await.map_err(internal)?;
            }
        } else {
            let shared = self
                .shared_pages(actor)
                .await?
                .into_iter()
                .any(|(shared, _)| shared.item_id == id);
            if !shared {
                return Err(AppError::Forbidden);
            }
            if target.owner != (Owner::User { user_id: actor }) {
                return Err(invalid(
                    "a shared page can be placed only in your own notebooks",
                ));
            }
            if self.items.has_members(target_id).await? {
                return Err(invalid(
                    "a shared page can be placed only in a private notebook",
                ));
            }
            let placement = (target_row.default_for != Some(actor)).then_some(target_id);
            repo::set_placement(&self.pool, actor, id, placement, self.clock.now())
                .await
                .map_err(internal)?;
        }
        self.page(actor, id).await
    }

    /// A page's current text without formatting, one block per line (VIEW), for the data
    /// export (HS3, T4.3.2).
    ///
    /// # Errors
    /// [`AppError::NotFound`] or [`AppError::Internal`].
    pub async fn page_text(&self, actor: Uuid, id: Uuid) -> Result<String, AppError> {
        self.page(actor, id).await?;
        let doc = crate::snapshots::load(&self.pool, id)
            .await
            .map_err(internal)?;
        Ok(crate::snapshots::plain_text(&doc))
    }

    /// A page's version history, newest first, older than `before` if given (VIEW, Y3).
    ///
    /// # Errors
    /// [`AppError::NotFound`] or [`AppError::Internal`].
    pub async fn versions(
        &self,
        actor: Uuid,
        page: Uuid,
        before: Option<i32>,
    ) -> Result<Vec<PageVersion>, AppError> {
        self.page(actor, page).await?;
        let rows = repo::versions(&self.pool, page, before, VERSIONS_PAGE)
            .await
            .map_err(internal)?;
        Ok(rows.into_iter().map(listed).collect())
    }

    /// One version's content (VIEW, Y3).
    ///
    /// # Errors
    /// [`AppError::NotFound`] if the page or the version is not there, or [`AppError::Internal`].
    pub async fn version(
        &self,
        actor: Uuid,
        page: Uuid,
        version: i32,
    ) -> Result<PageVersionContent, AppError> {
        self.page(actor, page).await?;
        let (row, state) = repo::snapshot(&self.pool, page, version)
            .await
            .map_err(internal)?
            .ok_or(AppError::NotFound)?;
        Ok(PageVersionContent {
            version: row.version,
            created_at: row.created_at,
            plain_text: row.plain_text,
            state: base64::engine::general_purpose::STANDARD.encode(state),
        })
    }

    /// Brings back an old version as a new change (EDIT, Y3, ARCHITECTURE §9). The current
    /// content is kept as a version first and the result becomes the newest version, so nothing
    /// in the history is lost; open editors receive the change at once.
    ///
    /// # Errors
    /// [`AppError::NotFound`], [`AppError::Forbidden`] without EDIT, [`AppError::Conflict`] for a
    /// page in the trash, or [`AppError::Internal`].
    pub async fn restore_version(
        &self,
        actor: Uuid,
        page: Uuid,
        version: i32,
        collab: &Collab,
    ) -> Result<PageVersion, AppError> {
        let item = self.page(actor, page).await?.item;
        self.permissions
            .require(&self.pool, actor, page, Perms::EDIT)
            .await?;
        if item.deleted_at.is_some() {
            return Err(AppError::Conflict(
                "the item is in the trash; restore it first".into(),
            ));
        }
        let (_, state) = repo::snapshot(&self.pool, page, version)
            .await
            .map_err(internal)?
            .ok_or(AppError::NotFound)?;
        let target = snapshots::rebuild(Some(&state), &[]).map_err(internal)?;
        snapshots::compact(&self.pool, page, self.clock.now())
            .await
            .map_err(internal)?;
        collab.restore(page, &target, actor).await?;
        snapshots::compact(&self.pool, page, self.clock.now())
            .await
            .map_err(internal)?;
        let latest = repo::versions(&self.pool, page, None, 1)
            .await
            .map_err(internal)?
            .pop()
            .ok_or_else(|| AppError::Internal("restored page has no version".into()))?;
        Ok(listed(latest))
    }
}
