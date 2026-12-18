//! Notebooks, pages, their versions, the process of a page, embeds and link previews.

use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use crate::items::{Item, TeamVisibilityMode};

/// A provider whose content may be embedded (ADR-0013).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "EmbedProvider")]
pub enum Provider {
    Youtube,
    Spotify,
    Soundcloud,
    GoogleDrive,
    /// Sent by a newer server; only ever read.
    #[serde(other)]
    #[ts(skip)]
    Unknown,
}

/// `GET /embeds/preview` query.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PreviewQuery {
    pub url: String,
}

/// What the editor inserts for a link.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(export, rename = "LinkPreview")]
pub enum Preview {
    /// An allowed provider: shown in an iframe of `embed_url` on the web, as a card with its
    /// cover, title and source in the app (T8.6.7). The title and the cover (an https picture)
    /// come from the provider when it tells them; older servers leave them out.
    Embed {
        url: String,
        provider: Provider,
        embed_url: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        title: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        image: Option<String>,
    },
    /// Any other page: a card. Every field may be missing.
    Link {
        url: String,
        title: Option<String>,
        description: Option<String>,
        image: Option<String>,
        site_name: Option<String>,
    },
    /// Sent by a newer server; only ever read.
    #[serde(other)]
    #[ts(skip)]
    Unknown,
}

/// `POST /notebooks` body.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CreateNotebookRequest {
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub description: Option<String>,
}

/// `POST /teams/{team_id}/notebooks` body (Y2, T5.1.5): visible to the whole team, or to the
/// chosen people (`visibility: "assignees"`) and managers and above.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CreateTeamNotebookRequest {
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub description: Option<String>,
    /// `all` when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub visibility: Option<TeamVisibilityMode>,
    /// Chosen team members who edit its pages.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub editors: Option<Vec<Uuid>>,
    /// Chosen team members who read its pages; an editor listed here stays an editor.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub viewers: Option<Vec<Uuid>>,
}

/// `POST /notebooks/{id}/pages` body. The page belongs to the notebook's owner (Y5).
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CreatePageRequest {
    pub title: String,
}

/// A notebook in the caller's list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct NotebookSummary {
    pub item: Item,
    /// The notebook every user gets once, automatically.
    pub is_default: bool,
    /// Someone besides the owner is a member: the UI shows an "ortak" badge (Y2).
    pub shared: bool,
}

/// A page as the API returns it. Its owner is the notebook's owner (Y5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, rename = "NotebookPage")]
pub struct Page {
    pub item: Item,
    pub notebook_id: Uuid,
    /// Set when this is an item's process page.
    pub process_of_item_id: Option<Uuid>,
    /// For someone the page was shared with in its own right who cannot see its notebook: the
    /// notebook of theirs it shows in (Y7). Personal; it gives nobody access.
    pub placed_in: Option<Uuid>,
}

/// `PUT /pages/{id}/notebook` body (Y8). The owner moves the page, which changes who can see
/// it; anyone else moves only where it shows for them, among their own private notebooks.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct MovePageRequest {
    pub notebook_id: Uuid,
}

/// A notebook with the pages the caller can see, oldest first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Notebook {
    pub item: Item,
    pub is_default: bool,
    pub pages: Vec<Page>,
}

/// One version of a page in its history (PRD Y3): a snapshot, newest first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct PageVersion {
    pub version: i32,
    #[ts(type = "string")]
    pub created_at: DateTime<Utc>,
    /// The first line of the version's text, for the list.
    pub preview: String,
}

/// A version's content: its text, and its Yjs state to show it read-only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct PageVersionContent {
    pub version: i32,
    #[ts(type = "string")]
    pub created_at: DateTime<Utc>,
    pub plain_text: String,
    /// The whole document as one Yjs update (v1), base64.
    pub state: String,
}

/// `GET /pages/{id}/versions` query.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct VersionsQuery {
    /// Only versions older than this one (the next page of the list).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<i32>,
}

/// The latest line of a process page (S3): "Barre'da kaldım · 3 gün önce".
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct StatusLine {
    pub text: String,
    /// The day of the entry the line came from; none for a line someone wrote.
    #[ts(type = "string | null")]
    pub date: Option<NaiveDate>,
}

/// The latest line of one item's process page, for cards (S3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ItemStatusLine {
    pub item_id: Uuid,
    pub line: StatusLine,
}

/// An item's process page with its latest line.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ProcessPage {
    pub page: Page,
    pub latest: Option<StatusLine>,
}

/// `GET /process-lines` query: comma-separated item ids.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProcessLinesQuery {
    pub ids: String,
}
