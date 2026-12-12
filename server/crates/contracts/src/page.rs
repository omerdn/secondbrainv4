//! Cursor pagination: `?limit=&cursor=` in, a [`Page`] out.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Raw query-string parameters (`?limit=20&cursor=...`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PageParams {
    /// Requested page size.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
    /// Cursor from a previous page's `next_cursor`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cursor: Option<String>,
}

/// Opaque continuation token. Clients must treat it as a black box.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(transparent)]
#[ts(export)]
pub struct Cursor(pub String);

impl Cursor {
    /// The encoded string.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// One page of results.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Page<T> {
    /// Items on this page, at most `limit`.
    pub items: Vec<T>,
    /// Cursor for the next page; `None` on the last page.
    pub next_cursor: Option<Cursor>,
}
