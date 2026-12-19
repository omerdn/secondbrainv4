//! Notebooks and their pages (PRD `Y1`–`Y3`, `Y5`–`Y9`, `V2`–`V4`, T8.6.9): what the screen reads,
//! where it opens, where a page may move and who has it open. The screen is `feature-notes`.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::contracts::access::Explanation;
use crate::contracts::items::{ItemLink, ItemMembers, Owner};
use crate::contracts::notebooks::{
    Notebook, NotebookSummary, Page, PageVersion, PageVersionContent,
};
use crate::route::{Route, Screen};
use crate::state::{Query, Topic};

/// The user's notebooks; the server makes the default one on the first call (`Y7`).
pub fn notebooks() -> Query<Vec<NotebookSummary>> {
    Query::new("/notebooks")
        .about(Topic::kind("notebook"))
        .about(Topic::kind("page"))
}

/// A notebook with the pages the user sees in it.
pub fn notebook(id: Uuid) -> Query<Notebook> {
    Query::new(format!("/notebooks/{id}"))
        .about(Topic::Item(id))
        .about(Topic::kind("page"))
}

pub fn page(id: Uuid) -> Query<Page> {
    Query::new(format!("/pages/{id}")).about(Topic::Item(id))
}

/// What the user may do with an object (`V3`, `V4`, `V6`).
pub fn explanation(id: Uuid) -> Query<Explanation> {
    Query::new(format!("/access/items/{id}/explanation"))
        .about(Topic::Item(id))
        .about(Topic::Items)
}

/// What the page is linked to; only what the user can see comes (`V9`).
pub fn links(id: Uuid) -> Query<Vec<ItemLink>> {
    Query::new(format!("/items/{id}/links"))
        .about(Topic::Item(id))
        .about(Topic::Items)
}

pub fn members(id: Uuid) -> Query<ItemMembers> {
    Query::new(format!("/items/{id}/members")).about(Topic::Item(id))
}

/// The page's versions, newest first (`Y3`).
pub fn versions(id: Uuid) -> Query<Vec<PageVersion>> {
    Query::new(format!("/pages/{id}/versions")).about(Topic::Item(id))
}

pub fn version(id: Uuid, version: i32) -> Query<PageVersionContent> {
    Query::new(format!("/pages/{id}/versions/{version}"))
}

/// The last notebook and page open on this device, per user (`Y6`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Opened {
    pub notebook: Option<Uuid>,
    pub page: Option<Uuid>,
}

/// The notebook a page shows in for the user: their own placement, else its notebook (`Y7`).
pub fn shown_in(page: &Page) -> Uuid {
    page.placed_in.unwrap_or(page.notebook_id)
}

/// Which notebook to show: the one asked for, then the last one, then the default, then the
/// first. Only one the server listed: an id the user cannot see falls back.
pub fn pick_notebook(
    notebooks: &[NotebookSummary],
    asked: Option<Uuid>,
    last: Option<Uuid>,
) -> Option<Uuid> {
    let listed = |id: Option<Uuid>| id.filter(|id| notebooks.iter().any(|n| n.item.id == *id));
    listed(asked)
        .or_else(|| listed(last))
        .or_else(|| notebooks.iter().find(|n| n.is_default).map(|n| n.item.id))
        .or_else(|| notebooks.first().map(|n| n.item.id))
}

fn owned_by(notebook: &NotebookSummary, me: Uuid) -> bool {
    notebook.item.owner == Owner::User { user_id: me }
}

/// Where the page may go (`Y8`): its owner moves it among their own notebooks; anyone else moves
/// only their placement, among their own notebooks that nobody else sees. Never where it is.
pub fn move_targets(
    notebooks: &[NotebookSummary],
    page: &Page,
    me: Uuid,
    owns_page: bool,
) -> Vec<Uuid> {
    let here = shown_in(page);
    notebooks
        .iter()
        .filter(|notebook| notebook.item.id != here && owned_by(notebook, me))
        .filter(|notebook| owns_page || !notebook.shared)
        .map(|notebook| notebook.item.id)
        .collect()
}

/// Where an object the page is linked to opens (`Y9`): `routune://tasks/<id>`. `None` for a kind
/// the app has no screen for.
pub fn address_of(kind: &str, id: Uuid) -> Option<String> {
    let screen = match kind {
        "task" => Screen::Tasks,
        "routine" => Screen::Routines,
        "goal" => Screen::Goals,
        "tracker" => Screen::Trackers,
        "page" | "notebook" => Screen::Notebooks,
        _ => return None,
    };
    Some(
        Route {
            screen,
            detail: Some(id),
        }
        .address(),
    )
}

/// Someone with the page open (`Y9`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Present {
    pub id: String,
    pub name: String,
}

/// Who has the page open besides the user, once each, by name; someone open on two devices is one
/// person. `peers` are (user id, name) as the editors say.
pub fn present<'a>(
    peers: impl IntoIterator<Item = (Option<&'a str>, &'a str)>,
    me: &str,
) -> Vec<Present> {
    let mut seen = BTreeSet::new();
    let mut present: Vec<Present> = peers
        .into_iter()
        .filter_map(|(id, name)| {
            let id = id.unwrap_or(name);
            (id != me && seen.insert(id.to_owned())).then(|| Present {
                id: id.to_owned(),
                name: name.to_owned(),
            })
        })
        .collect();
    present.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.id.cmp(&b.id)));
    present
}

#[cfg(test)]
mod tests;
