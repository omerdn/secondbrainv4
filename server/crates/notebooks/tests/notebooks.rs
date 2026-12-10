//! Notebooks and pages (T2.5.1, PRD Y1, Y2, Y5, V9) against a real Postgres 17. Requires Docker
//! (or `TEST_DATABASE_URL`).

// Integration-test file: panics are the failure mechanism, including in helpers.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use access::{AccessConfig, AccessEngine, Relation, RelationTuple};
use chrono::{TimeZone, Utc};
use db::testing::TestDb;
use items::{ItemsAccessContext, ItemsService, Owner};
use kernel::{AppError, FixedClock};
use notebooks::{CreateNotebookRequest, CreatePageRequest, MovePageRequest, NotebooksService};
use uuid::Uuid;

struct World {
    db: TestDb,
    access: AccessEngine<ItemsAccessContext>,
    items: ItemsService,
    notebooks: NotebooksService,
    ali: Uuid,
    ayse: Uuid,
}

impl World {
    async fn new() -> Self {
        let db = TestDb::new().await;
        let access = AccessEngine::new(ItemsAccessContext, AccessConfig::default());
        let clock = Arc::new(FixedClock::new(
            Utc.with_ymd_and_hms(2026, 11, 26, 12, 0, 0).unwrap(),
        ));
        let items = ItemsService::new(db.pool().clone(), clock.clone(), access.clone())
            .with_protected(Arc::new(notebooks::DefaultNotebooks::new(
                db.pool().clone(),
            )));
        let notebooks =
            NotebooksService::new(db.pool().clone(), clock, access.clone(), items.clone());
        Self {
            db,
            access,
            items,
            notebooks,
            ali: Uuid::now_v7(),
            ayse: Uuid::now_v7(),
        }
    }

    async fn notebook(&self, owner: Uuid, title: &str) -> Uuid {
        self.notebooks
            .create(
                owner,
                CreateNotebookRequest {
                    title: title.into(),
                    description: None,
                },
            )
            .await
            .unwrap()
            .item
            .id
    }

    async fn move_page(
        &self,
        actor: Uuid,
        page: Uuid,
        to: Uuid,
    ) -> Result<notebooks::Page, AppError> {
        self.notebooks
            .move_page(actor, page, MovePageRequest { notebook_id: to })
            .await
    }

    async fn listed(&self, actor: Uuid, notebook: Uuid) -> Vec<Uuid> {
        self.notebooks
            .notebook(actor, notebook)
            .await
            .unwrap()
            .pages
            .iter()
            .map(|page| page.item.id)
            .collect()
    }

    async fn sees(&self, actor: Uuid, page: Uuid) -> bool {
        match self.notebooks.page(actor, page).await {
            Ok(_) => true,
            Err(AppError::NotFound) => false,
            Err(err) => panic!("{err:?}"),
        }
    }

    async fn grant(&self, tuple: RelationTuple) {
        let mut tx = self.db.pool().begin().await.unwrap();
        self.access.grant(&mut tx, tuple).await.unwrap();
        tx.commit().await.unwrap();
    }
}

fn page(title: &str) -> CreatePageRequest {
    CreatePageRequest {
        title: title.into(),
    }
}

#[tokio::test]
async fn y1_a_user_has_many_notebooks_with_the_default_first() {
    let w = World::new().await;
    let work = w.notebook(w.ali, "İş").await;
    let default = w.notebooks.ensure_default(w.ali, "Defterim").await.unwrap();
    let home = w.notebook(w.ali, "Ev").await;
    let list = w.notebooks.notebooks(w.ali).await.unwrap();
    let mut ids: Vec<Uuid> = list.iter().map(|n| n.item.id).collect();
    assert_eq!(ids[0], default);
    ids.sort();
    let mut expected = vec![default, work, home];
    expected.sort();
    assert_eq!(ids, expected);
    assert!(list[0].is_default);
    assert_eq!(list[0].item.title, "Defterim");
    assert!(!list[1].is_default && !list[2].is_default);
    // Nobody else sees them (V9).
    assert!(w.notebooks.notebooks(w.ayse).await.unwrap().is_empty());
}

#[tokio::test]
async fn the_default_notebook_is_created_once_even_when_asked_at_once() {
    let w = World::new().await;
    let calls = (0..8).map(|_| w.notebooks.ensure_default(w.ali, "Defterim"));
    let ids = futures_util::future::join_all(calls).await;
    let first = ids[0].as_ref().unwrap();
    assert!(ids.iter().all(|id| id.as_ref().unwrap() == first));
    assert_eq!(
        w.notebooks.ensure_default(w.ali, "Other").await.unwrap(),
        *first
    );
    let list = w.notebooks.notebooks(w.ali).await.unwrap();
    assert_eq!(list.iter().filter(|n| n.is_default).count(), 1);
    // Each user has their own.
    let hers = w
        .notebooks
        .ensure_default(w.ayse, "Defterim")
        .await
        .unwrap();
    assert_ne!(hers, *first);
}

#[tokio::test]
async fn y5_a_page_belongs_to_the_notebooks_owner_whoever_writes_it() {
    let w = World::new().await;
    let notebook = w.notebook(w.ali, "Ortak").await;
    w.grant(RelationTuple::new(notebook, Relation::Editor, w.ayse))
        .await;
    let created = w
        .notebooks
        .create_page(w.ayse, notebook, page("Toplantı notları"))
        .await
        .unwrap();
    assert_eq!(created.item.owner, Owner::User { user_id: w.ali });
    assert_eq!(created.item.created_by, w.ayse);
    assert_eq!(created.item.kind, "page");
    assert_eq!(created.notebook_id, notebook);
    // Both see it through the notebook; the page lists under it.
    for user in [w.ali, w.ayse] {
        assert_eq!(
            w.notebooks.page(user, created.item.id).await.unwrap(),
            created
        );
        let read = w.notebooks.notebook(user, notebook).await.unwrap();
        assert_eq!(read.pages, vec![created.clone()]);
    }
    // Editing is not owning: only Ali may delete it (Y5, V6).
    assert!(matches!(
        w.items.set_trashed(w.ayse, created.item.id, true).await,
        Err(AppError::Forbidden)
    ));
    w.items
        .set_trashed(w.ali, created.item.id, true)
        .await
        .unwrap();
    assert!(
        w.notebooks
            .notebook(w.ali, notebook)
            .await
            .unwrap()
            .pages
            .is_empty()
    );
}

#[tokio::test]
async fn v9_pages_follow_the_notebooks_visibility() {
    let w = World::new().await;
    let notebook = w.notebook(w.ali, "Gizli").await;
    let secret = w
        .notebooks
        .create_page(w.ali, notebook, page("Gizli sayfa"))
        .await
        .unwrap()
        .item
        .id;
    let stranger = Uuid::now_v7();
    assert!(matches!(
        w.notebooks.notebook(stranger, notebook).await,
        Err(AppError::NotFound)
    ));
    assert!(matches!(
        w.notebooks.page(stranger, secret).await,
        Err(AppError::NotFound)
    ));
    assert!(matches!(
        w.notebooks.create_page(stranger, notebook, page("x")).await,
        Err(AppError::NotFound)
    ));
    // Seeing a notebook is not enough to write in it.
    w.grant(RelationTuple::new(notebook, Relation::Viewer, w.ayse))
        .await;
    assert!(w.notebooks.page(w.ayse, secret).await.is_ok());
    assert!(matches!(
        w.notebooks.create_page(w.ayse, notebook, page("x")).await,
        Err(AppError::Forbidden)
    ));
}

#[tokio::test]
async fn pages_need_a_live_notebook_and_a_title() {
    let w = World::new().await;
    let notebook = w.notebook(w.ali, "Defter").await;
    assert!(matches!(
        w.notebooks.create_page(w.ali, notebook, page("  ")).await,
        Err(AppError::Validation(_))
    ));
    let task = w
        .items
        .create(
            w.ali,
            items::NewItem {
                kind: "task".into(),
                title: "Görev".into(),
                description: None,
            },
        )
        .await
        .unwrap()
        .id;
    assert!(matches!(
        w.notebooks.create_page(w.ali, task, page("x")).await,
        Err(AppError::NotFound)
    ));
    assert!(matches!(
        w.notebooks.notebook(w.ali, task).await,
        Err(AppError::NotFound)
    ));
    w.items.set_trashed(w.ali, notebook, true).await.unwrap();
    assert!(matches!(
        w.notebooks.create_page(w.ali, notebook, page("x")).await,
        Err(AppError::Conflict(_))
    ));
    assert!(w.notebooks.notebooks(w.ali).await.unwrap().is_empty());
}

#[tokio::test]
async fn y2_a_notebook_with_members_is_marked_shared_for_everyone() {
    let w = World::new().await;
    let shared = w.notebook(w.ali, "Ortak").await;
    let own = w.notebook(w.ali, "Kendi").await;
    let flag = |list: &[notebooks::NotebookSummary], id| {
        list.iter().find(|n| n.item.id == id).map(|n| n.shared)
    };
    let before = w.notebooks.notebooks(w.ali).await.unwrap();
    assert_eq!(flag(&before, shared), Some(false));
    w.grant(RelationTuple::new(shared, Relation::Viewer, w.ayse))
        .await;
    let after = w.notebooks.notebooks(w.ali).await.unwrap();
    assert_eq!(flag(&after, shared), Some(true));
    assert_eq!(flag(&after, own), Some(false));
    // The member sees it shared too, and does not see Ali's other notebook.
    let hers = w.notebooks.notebooks(w.ayse).await.unwrap();
    assert_eq!(flag(&hers, shared), Some(true));
    assert_eq!(flag(&hers, own), None);
}

/// `access.revoked` outbox events: (item, users).
async fn revoked(w: &World) -> Vec<(Uuid, Vec<Uuid>)> {
    let payloads: Vec<serde_json::Value> = sqlx::query_scalar(
        "SELECT payload FROM outbox WHERE event_type = 'access.revoked' ORDER BY created_at, id",
    )
    .fetch_all(w.db.pool())
    .await
    .unwrap();
    payloads
        .into_iter()
        .map(|p| {
            let e: access::AccessRevoked = serde_json::from_value(p).unwrap();
            (e.item_id, e.user_ids)
        })
        .collect()
}

#[tokio::test]
async fn y7_a_page_shared_with_someone_shows_in_their_default_notebook_only() {
    let w = World::new().await;
    let carl = Uuid::now_v7();
    let private = w.notebook(w.ali, "Özel").await;
    let other = w.notebook(w.ali, "Başka").await;
    let shared = w
        .notebooks
        .create_page(w.ali, private, page("Paylaşılan"))
        .await
        .unwrap();
    let hidden = w
        .notebooks
        .create_page(w.ali, private, page("Gizli"))
        .await
        .unwrap();
    let elsewhere = w
        .notebooks
        .create_page(w.ali, other, page("Başka"))
        .await
        .unwrap();
    let ayse_default = w
        .notebooks
        .ensure_default(w.ayse, "Defterim")
        .await
        .unwrap();
    w.notebooks.ensure_default(carl, "Defterim").await.unwrap();
    w.grant(RelationTuple::new(shared.item.id, Relation::Viewer, w.ayse))
        .await;

    // V2: a page member sees the page, and only that page.
    assert!(w.sees(w.ayse, shared.item.id).await);
    assert!(!w.sees(w.ayse, hidden.item.id).await);
    assert!(!w.sees(w.ayse, elsewhere.item.id).await);
    assert!(!w.sees(carl, shared.item.id).await);
    let mut both = vec![shared.item.id, hidden.item.id];
    both.sort();
    // Y7: it shows in her default notebook, not Ali's notebook, which stays hidden (V9).
    assert_eq!(w.listed(w.ayse, ayse_default).await, [shared.item.id]);
    let read = w.notebooks.page(w.ayse, shared.item.id).await.unwrap();
    assert_eq!(read.placed_in, Some(ayse_default));
    assert!(matches!(
        w.notebooks.notebook(w.ayse, private).await,
        Err(AppError::NotFound)
    ));
    let titles: Vec<String> = w
        .notebooks
        .notebooks(w.ayse)
        .await
        .unwrap()
        .into_iter()
        .map(|n| n.item.title)
        .collect();
    assert_eq!(titles, ["Defterim"]);
    // Ali, the owner, sees it where it is, with no placement.
    let mut listed = w.listed(w.ali, private).await;
    listed.sort();
    assert_eq!(listed, both);
    assert_eq!(
        w.notebooks
            .page(w.ali, shared.item.id)
            .await
            .unwrap()
            .placed_in,
        None
    );

    // Someone who sees the notebook anyway does not get a second copy in their own.
    let carl_default = w.notebooks.ensure_default(carl, "Defterim").await.unwrap();
    w.grant(RelationTuple::new(private, Relation::Viewer, carl))
        .await;
    w.grant(RelationTuple::new(shared.item.id, Relation::Viewer, carl))
        .await;
    assert!(w.listed(carl, carl_default).await.is_empty());
    let mut listed = w.listed(carl, private).await;
    listed.sort();
    assert_eq!(listed, both);
}

#[tokio::test]
async fn y8_someone_else_moves_only_their_placement_among_their_private_notebooks() {
    let w = World::new().await;
    let carl = Uuid::now_v7();
    let notebook = w.notebook(w.ali, "Ali").await;
    let shared = w
        .notebooks
        .create_page(w.ali, notebook, page("Paylaşılan"))
        .await
        .unwrap();
    let id = shared.item.id;
    let ayse_default = w
        .notebooks
        .ensure_default(w.ayse, "Defterim")
        .await
        .unwrap();
    let reading = w.notebook(w.ayse, "Okuma").await;
    let with_carl = w.notebook(w.ayse, "Carl ile").await;
    w.grant(RelationTuple::new(with_carl, Relation::Viewer, carl))
        .await;
    w.grant(RelationTuple::new(id, Relation::Editor, w.ayse))
        .await;

    let moved = w.move_page(w.ayse, id, reading).await.unwrap();
    assert_eq!(moved.placed_in, Some(reading));
    assert_eq!(
        moved.notebook_id, notebook,
        "the page itself did not move (Y5)"
    );
    assert_eq!(w.listed(w.ayse, reading).await, [id]);
    assert!(w.listed(w.ayse, ayse_default).await.is_empty());
    assert_eq!(w.listed(w.ali, notebook).await, [id]);

    // Only her private notebooks: not one Carl is in, not someone else's.
    assert!(matches!(
        w.move_page(w.ayse, id, with_carl).await,
        Err(AppError::Validation(_))
    ));
    assert!(matches!(
        w.move_page(w.ayse, id, notebook).await,
        Err(AppError::NotFound)
    ));
    // A placement opens nothing: once Carl joins "Okuma", he still does not see the page.
    w.grant(RelationTuple::new(reading, Relation::Viewer, carl))
        .await;
    assert!(!w.sees(carl, id).await);
    assert!(w.listed(carl, reading).await.is_empty());
    // A notebook that stops being hers to place in sends the page back to her default one.
    assert_eq!(
        w.notebooks.page(w.ayse, id).await.unwrap().placed_in,
        Some(ayse_default)
    );
    assert_eq!(w.listed(w.ayse, ayse_default).await, [id]);
    assert!(w.listed(w.ayse, reading).await.is_empty());

    // Back to the default notebook explicitly.
    let second = w.notebook(w.ayse, "İkinci").await;
    w.move_page(w.ayse, id, second).await.unwrap();
    let back = w.move_page(w.ayse, id, ayse_default).await.unwrap();
    assert_eq!(back.placed_in, Some(ayse_default));
    assert!(w.listed(w.ayse, second).await.is_empty());

    // Nobody without the page can place it, nor tell it exists (V9).
    let carls = w.notebook(carl, "Carl").await;
    assert!(matches!(
        w.move_page(carl, id, carls).await,
        Err(AppError::NotFound)
    ));
}

#[tokio::test]
async fn y8_the_owner_moves_the_page_and_access_follows_v8_v10() {
    let w = World::new().await;
    let (carl, deniz) = (Uuid::now_v7(), Uuid::now_v7());
    let private = w.notebook(w.ali, "Özel").await;
    let team = w.notebook(w.ali, "Ekip").await;
    w.grant(RelationTuple::new(team, Relation::Viewer, carl))
        .await;
    let created = w
        .notebooks
        .create_page(w.ali, private, page("Plan"))
        .await
        .unwrap();
    let id = created.item.id;
    w.grant(RelationTuple::new(id, Relation::Viewer, w.ayse))
        .await;

    // Into the shared notebook: its members gain the page (V7 warned beforehand).
    let moved = w.move_page(w.ali, id, team).await.unwrap();
    assert_eq!(moved.notebook_id, team);
    assert!(w.sees(carl, id).await);
    assert_eq!(w.listed(w.ali, team).await, [id]);
    assert!(w.listed(w.ali, private).await.is_empty());
    assert_eq!(w.listed(carl, team).await, [id]);
    // Carl sees it through the notebook: he may not move it, nor place it.
    let carls = w.notebook(carl, "Carl").await;
    assert!(matches!(
        w.move_page(carl, id, carls).await,
        Err(AppError::Forbidden)
    ));

    // Out again: Carl loses it at once and his open sessions are told to close (V10). Ayşe, a
    // member of the page itself, keeps it (V2).
    w.move_page(w.ali, id, private).await.unwrap();
    assert!(!w.sees(carl, id).await);
    assert!(w.sees(w.ayse, id).await);
    assert!(revoked(&w).await.contains(&(id, vec![carl])));

    // Only among the owner's notebooks: not one he merely edits.
    let ayses = w.notebook(w.ayse, "Ayşe").await;
    w.grant(RelationTuple::new(ayses, Relation::Editor, w.ali))
        .await;
    assert!(matches!(
        w.move_page(w.ali, id, ayses).await,
        Err(AppError::Validation(_))
    ));
    // Not to a notebook he cannot see, and not to something that is not a notebook.
    let hidden = w.notebook(deniz, "Deniz").await;
    assert!(matches!(
        w.move_page(w.ali, id, hidden).await,
        Err(AppError::NotFound)
    ));
    let other_page = w
        .notebooks
        .create_page(w.ali, private, page("Başka"))
        .await
        .unwrap();
    assert!(matches!(
        w.move_page(w.ali, id, other_page.item.id).await,
        Err(AppError::Validation(_))
    ));
    // Not to a notebook in the trash.
    let old = w.notebook(w.ali, "Eski").await;
    w.items.set_trashed(w.ali, old, true).await.unwrap();
    assert!(matches!(
        w.move_page(w.ali, id, old).await,
        Err(AppError::Conflict(_))
    ));
}

#[tokio::test]
async fn y7_the_default_notebook_cannot_be_deleted_or_handed_over_but_can_be_renamed() {
    let w = World::new().await;
    let default = w.notebooks.ensure_default(w.ali, "Defterim").await.unwrap();
    assert!(matches!(
        w.items.set_trashed(w.ali, default, true).await,
        Err(AppError::Conflict(_))
    ));
    assert_eq!(
        w.notebooks.notebooks(w.ali).await.unwrap()[0].item.id,
        default
    );
    w.grant(RelationTuple::new(default, Relation::Editor, w.ayse))
        .await;
    assert!(matches!(
        w.items.transfer_ownership(w.ali, default, w.ayse).await,
        Err(AppError::Validation(_))
    ));
    let renamed = w
        .items
        .update(
            w.ali,
            default,
            items::ItemChanges {
                title: Some("Günlük".into()),
                description: None,
            },
        )
        .await
        .unwrap();
    assert_eq!(renamed.title, "Günlük");
    // Any other notebook still goes to the trash.
    let other = w.notebook(w.ali, "Başka").await;
    w.items.set_trashed(w.ali, other, true).await.unwrap();
}
