//! Search across everything the user sees.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::items::Item;

/// `GET /search` query.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SearchQuery {
    #[serde(default)]
    pub q: String,
}

/// Where a result matched.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum SearchField {
    Title,
    Tag,
    Description,
    Content,
    /// Sent by a newer server; only ever read.
    #[serde(other)]
    #[ts(skip)]
    Unknown,
}

/// One result: an item the caller can view (AR2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SearchHit {
    pub item: Item,
    pub field: SearchField,
    /// The matching tag's name, or an excerpt of the page.
    pub snippet: Option<String>,
}
