//! The tag strip and the app-wide filter (T8.4.8), started with every user who signs in.

use client_core::preferences::DevicePreferences;
use client_core::tags::TagFilter;
use client_ui::shell::AppWindow;
use feature_tags::{Surroundings, TagsPanel};

use crate::account::Signing;

/// Connects the strip and the Tags screen. Module screens follow `filter` (ADR-0027).
pub fn start(
    window: &AppWindow,
    signing: &Signing,
    preferences: DevicePreferences,
    filter: TagFilter,
) -> TagsPanel<AppWindow> {
    let panel = TagsPanel::attach(
        window,
        Surroundings {
            store: signing.store.clone(),
            preferences,
            filter,
        },
    );
    let following = panel.clone();
    signing.when_entered(move |user| following.follow(user.id.into()));
    panel
}
