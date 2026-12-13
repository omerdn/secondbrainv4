//! The export of everything one person has (PRD VD).

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

/// The two files of an export.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "DataExportFile")]
pub enum ExportFile {
    Json,
    Markdown,
}

impl ExportFile {
    /// From the last path segment of a download link.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "routune.json" => Some(Self::Json),
            "routune.md" => Some(Self::Markdown),
            _ => None,
        }
    }

    /// The file name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Json => "routune.json",
            Self::Markdown => "routune.md",
        }
    }
}

/// Where an export stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "DataExportStatus")]
pub enum ExportStatus {
    Pending,
    Ready,
    Failed,
}

/// `GET`/`POST /account/exports`: the caller's latest export.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct DataExport {
    pub id: Uuid,
    pub status: ExportStatus,
    #[ts(type = "string")]
    pub created_at: DateTime<Utc>,
    /// The links stop working then.
    #[ts(type = "string")]
    pub expires_at: DateTime<Utc>,
    /// API paths of the files, set once ready: `/exports/{token}/routune.json` and `.md`.
    pub json_path: Option<String>,
    pub markdown_path: Option<String>,
}
