//! The settings window and the user menu that opens it (T8.4.5). What they do is in
//! `feature-settings`; here they get what the app around them has.

use client_core::contracts::identity::CurrentUser;
use client_core::preferences::DevicePreferences;
use client_core::state::Topic;
use client_ui::settings::Settings;
use client_ui::shell::{AppWindow, Navigation};
use feature_settings::{SettingsPanel, Surroundings};
use slint::ComponentHandle;
use tokio::runtime::Runtime;

use crate::account::Signing;

/// The libraries this build is made with and their licenses, one per line.
pub const LICENSES: &str = include_str!(concat!(env!("OUT_DIR"), "/licenses.txt"));

/// Connects the settings and the user menu of `window`.
pub fn start(
    window: &AppWindow,
    signing: &Signing,
    runtime: &Runtime,
    origin: &str,
    preferences: DevicePreferences,
    open: impl Fn(&str) + 'static,
) -> SettingsPanel<AppWindow> {
    let localization = signing.localization.clone();
    let user_window = window.as_weak();
    let panel = SettingsPanel::attach(
        window,
        Surroundings {
            api: signing.api.clone(),
            runtime: runtime.handle().clone(),
            origin: origin.to_owned(),
            preferences,
            localization: signing.localization.clone(),
            session: signing.session.clone(),
            version: client_core::VERSION.to_owned(),
            licenses: LICENSES.to_owned(),
            open: Box::new(open),
            modules_changed: {
                let store = signing.store.clone();
                // The objects of a module that is off are no longer seen anywhere.
                Box::new(move || store.invalidate(&[Topic::Modules, Topic::Items]))
            },
            user_changed: Box::new(move |user: &CurrentUser| {
                localization.follow(Some(user));
                if let Some(window) = user_window.upgrade() {
                    window
                        .global::<Navigation<'_>>()
                        .set_user_name(user.username.as_str().into());
                }
            }),
        },
    );
    let menu = panel.clone();
    let weak = window.as_weak();
    window
        .global::<Navigation<'_>>()
        .on_user_chose(move |index| match index {
            0 => menu.open(),
            _ => {
                if let Some(window) = weak.upgrade() {
                    window.global::<Settings<'_>>().set_asking_sign_out(true);
                }
            }
        });
    panel
}
