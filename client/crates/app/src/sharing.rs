//! An object's people and sharing (T8.4.6). What the window does is in `feature-sharing`; the
//! object detail opens it (T8.4.7).

use client_ui::shell::AppWindow;
use feature_sharing::{SharingPanel, Surroundings};
use tokio::runtime::Runtime;

use crate::account::Signing;

/// Connects the sharing window of `window`.
pub fn start(window: &AppWindow, signing: &Signing, runtime: &Runtime) -> SharingPanel<AppWindow> {
    SharingPanel::attach(
        window,
        Surroundings {
            api: signing.api.clone(),
            runtime: runtime.handle().clone(),
            localization: signing.localization.clone(),
        },
    )
}
