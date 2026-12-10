//! `notebooks`: Notebooks, pages and the collaborative editing server (ADR-0005, ADR-0011).
//!
//! - Notebooks and pages (T2.5.1, PRD Y1, Y2, Y5); team notebooks and their pages (T5.1.5): detail rows of `notebook` and `page` items;
//!   items are only reached through [`items::ItemsService`] (ADR-0007).
//! - [`collab`]: `GET /collab/{page_id}`, y-sync over WebSocket on [`yrs`] (T2.5.2).
//! - [`embeds`]: allowed embeds and SSRF-guarded link previews (T2.5.8, PRD Y4, ADR-0013).
//! - [`process`]: process pages and entry notes on them (T2.5.5, PRD S1–S3, T3).
//! - [`snapshots`]: compaction, plain text and the version history (T2.5.3, T2.5.4, PRD Y3).

pub mod collab;
pub mod embeds;
pub mod http;
mod model;
pub mod process;
mod protect;
pub mod repo;
mod search;
mod service;
pub mod snapshots;

pub use model::{
    CreateNotebookRequest, CreatePageRequest, CreateTeamNotebookRequest, MovePageRequest, Notebook,
    NotebookSummary, Page, PageVersion, PageVersionContent, TEAM_NOTEBOOK_MAX_PEOPLE,
    VersionsQuery, default_title,
};
pub use protect::DefaultNotebooks;
pub use service::NotebooksService;
