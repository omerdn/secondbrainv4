//! `V6` Only the owner may delete a page or an item.

use access::Relation as R;
use items::{ItemChanges, NewItem};
use kernel::AppError;

use crate::support::{World, id, t};

/// Ayşe is an assignee of Ali's task and can edit it, but deleting it is forbidden; Ali can.
#[tokio::test]
async fn only_the_owner_deletes_an_item() {
    let world = World::new().await;
    let items = world.items();
    let (ali, ayse) = (id(), id());
    let task = items
        .create(
            ali,
            NewItem {
                kind: "task".into(),
                title: "Plan".into(),
                description: None,
            },
        )
        .await
        .unwrap();
    world.grant(&[t(task.id, R::Assignee, ayse)]).await;

    let edit = ItemChanges {
        title: Some("Plan the trip".into()),
        description: None,
    };
    items.update(ayse, task.id, edit).await.unwrap();
    assert!(matches!(
        items.set_trashed(ayse, task.id, true).await,
        Err(AppError::Forbidden)
    ));
    assert!(
        items
            .set_trashed(ali, task.id, true)
            .await
            .unwrap()
            .deleted_at
            .is_some()
    );
}

/// Ayşe edits Ali's page through a link; deleting the page is forbidden.
#[tokio::test]
async fn link_editors_cannot_delete_a_page() {
    let world = World::new().await;
    let items = world.items();
    let (ali, ayse) = (id(), id());
    let page = world.item(ali, "page", "P").await;
    let task = world.item(ali, "task", "T").await;
    world.grant(&[t(task.id, R::Assignee, ayse)]).await;
    items.link(ali, page.id, task.id).await.unwrap();

    let edit = ItemChanges {
        title: Some("P, edited".into()),
        description: None,
    };
    items.update(ayse, page.id, edit).await.unwrap();
    assert!(matches!(
        items.set_trashed(ayse, page.id, true).await,
        Err(AppError::Forbidden)
    ));
    assert!(items.get(ayse, page.id).await.unwrap().deleted_at.is_none());
    assert!(
        items
            .set_trashed(ali, page.id, true)
            .await
            .unwrap()
            .deleted_at
            .is_some()
    );
}

/// T7.7.5: Ayşe edits the pages of Ali's notebook, but deleting a page or the notebook is
/// forbidden (403, not "not found": she can see them). Only Ali deletes.
#[tokio::test]
async fn notebook_editors_cannot_delete_its_pages_or_the_notebook() {
    let world = World::new().await;
    let items = world.items();
    let (ali, _) = world.person("Ali").await;
    let (ayse, ayse_email) = world.person("Ayşe").await;
    world.befriend(ali, ayse, &ayse_email).await;
    let (notebook, page) = world
        .shared_notebook(ali, ayse, items::InvitationRole::Editor)
        .await;
    let edit = ItemChanges {
        title: Some("P, edited".into()),
        description: None,
    };
    items.update(ayse, page, edit).await.unwrap();
    for target in [page, notebook] {
        assert!(matches!(
            items.set_trashed(ayse, target, true).await,
            Err(AppError::Forbidden)
        ));
        assert!(items.get(ayse, target).await.unwrap().deleted_at.is_none());
    }
    assert!(
        items
            .set_trashed(ali, page, true)
            .await
            .unwrap()
            .deleted_at
            .is_some()
    );
}
