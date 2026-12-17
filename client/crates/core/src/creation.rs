//! What follows creating an object in every window that creates one (PRD `D12`, T8.5.2, T8.5.4): its
//! tags, and the goal it goes to. A goal whose members would see more is linked only after a
//! warning (`V7`); the object stays whatever happens here.

use std::sync::Arc;

use uuid::Uuid;

use crate::api::{ApiError, Change, Nothing, Submission};
use crate::contracts::access::{AccessPreview, PreviewRequest};
use crate::contracts::items::{Item, Owner};
use crate::contracts::page::Page;
use crate::state::{Data, Mutation, Query, Status, Store, Topic};
use crate::task;

/// The first answer to `query`; `None` when it failed or the session ended.
pub async fn once<T: Data>(store: &Store, query: &Query<T>) -> Option<Arc<T>> {
    let mut observer = store.observe(query);
    loop {
        let snapshot = observer.snapshot();
        match (snapshot.status, snapshot.data) {
            (Status::Failed(_), _) => return None,
            (Status::Ready, Some(data)) => return Some(data),
            _ => {}
        }
        if !observer.changed().await {
            return None;
        }
    }
}

/// The goals a new object may go to (`D8`, `D12`); `None` when they cannot be read. Another's goal
/// is offered only if the server says the user may link to it.
pub async fn offered_goals(store: &Store, me: Option<Uuid>) -> Option<Vec<(Uuid, String)>> {
    let page: Arc<Page<Item>> = once(store, &task::open_goals()).await?;
    let me = me.unwrap_or_default();
    let mut linkable = Vec::new();
    for goal in &page.items {
        let others = matches!(goal.owner, Owner::User { user_id } if user_id != me);
        if others
            && once(store, &task::explanation(goal.id))
                .await
                .is_some_and(|explanation| task::links(&explanation.permissions))
        {
            linkable.push(goal.id);
        }
    }
    Some(
        task::offered_goals(&page.items, me, |id| linkable.contains(&id))
            .into_iter()
            .map(|goal| (goal.id, goal.title.clone()))
            .collect(),
    )
}

/// Gives a new object its tags, one after the other, until one fails.
pub async fn tag(
    store: &Store,
    item: Uuid,
    tags: impl IntoIterator<Item = Uuid>,
) -> Result<(), ApiError> {
    for tag in tags {
        let mutation = Mutation::new(Change::put(format!("/items/{item}/tags/{tag}"))).affects([
            Topic::Item(item),
            Topic::Items,
            Topic::Tags,
        ]);
        let _: Nothing = store.submit(&mut Submission::default(), mutation).await?;
    }
    Ok(())
}

/// Who would see what if `item` joined `goal` (`D9`, `V7`). Without objects nobody sees more, and
/// it may be linked without a question.
pub async fn preview_goal(
    store: &Store,
    goal: Uuid,
    item: Uuid,
) -> Result<AccessPreview, ApiError> {
    let body = PreviewRequest::GoalLink {
        goal_id: goal,
        item_id: item,
    };
    let mutation = Mutation::new(Change::post("/access/preview").json(&body));
    store.submit(&mut Submission::default(), mutation).await
}

/// Links `item` to `goal`.
pub async fn link_goal(store: &Store, goal: Uuid, item: Uuid) -> Result<(), ApiError> {
    let mutation = Mutation::new(Change::put(format!("/goals/{goal}/links/{item}"))).affects([
        Topic::Item(goal),
        Topic::Item(item),
        Topic::Items,
    ]);
    let _: Nothing = store.submit(&mut Submission::default(), mutation).await?;
    Ok(())
}
