//! What a client asks before anything else: is the server up, and is this version still supported.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Body of `GET /health`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Health {
    /// Always `"ok"` when the process is serving.
    pub status: String,
}

/// Body of `GET /client/policy`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ClientPolicy {
    pub ios: PlatformPolicy,
    pub android: PlatformPolicy,
    pub desktop: PlatformPolicy,
}

/// Version policy of one platform.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct PlatformPolicy {
    /// Oldest supported version (`major.minor.patch`); `null` = every version is supported.
    pub min_version: Option<String>,
    /// Where a user gets the current version.
    pub download_url: Option<String>,
}
