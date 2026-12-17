//! Whether the app can be used (T8.4.4, PRD `BP1`–`BP3`, ADR-0023): the connection decides between
//! the app, the "no connection" screen and the layer over the app; the server's version policy
//! decides whether this build is still accepted.

use client_core::api::{Api, Platform};
use client_core::connection::{Connection, ConnectionState};
use client_core::contracts::client::ClientPolicy;
use client_core::version;
use client_ui::shell::AppWindow;
use client_ui::status::{LinkState, Status};
use slint::ComponentHandle;
use tokio::runtime::Runtime;

fn shown(state: ConnectionState) -> LinkState {
    match state {
        ConnectionState::Starting => LinkState::Starting,
        ConnectionState::Blocked => LinkState::Blocked,
        ConnectionState::Online => LinkState::Online,
        ConnectionState::Reconnecting => LinkState::Reconnecting,
    }
}

/// Shows what the connection allows from now on, and asks for the version policy whenever the
/// connection comes up. `open` takes the address of the new version.
pub fn start(
    window: &AppWindow,
    connection: &Connection,
    api: &Api,
    runtime: &Runtime,
    platform: Platform,
    version: &'static str,
    open: impl Fn(&str) + 'static,
) -> Result<(), slint::PlatformError> {
    let status = window.global::<Status<'_>>();
    {
        let connection = connection.clone();
        status.on_retry(move || connection.retry());
    }
    {
        let window = window.as_weak();
        status.on_download(move || {
            if let Some(window) = window.upgrade() {
                open(window.global::<Status<'_>>().get_download_url().as_str());
            }
        });
    }

    let mut state = connection.state();
    let current = *state.borrow_and_update();
    status.set_link(shown(current));
    let check = {
        let window = window.as_weak();
        let api = api.clone();
        let runtime = runtime.handle().clone();
        move || {
            let api = api.clone();
            let asked =
                runtime.spawn(async move { api.get::<ClientPolicy>("/client/policy", &[]).await });
            let window = window.clone();
            async move {
                // Unknown is not too old: the next connection asks again.
                let Ok(Ok(policy)) = asked.await else {
                    return;
                };
                let policy = version::policy_for(&policy, platform);
                let supported = version::is_supported(version, policy.min_version.as_deref());
                if let Some(window) = window.upgrade() {
                    let status = window.global::<Status<'_>>();
                    status.set_download_url(policy.download_url.clone().unwrap_or_default().into());
                    status.set_update_required(!supported);
                    if !supported {
                        tracing::warn!(version, "this version is no longer accepted");
                    }
                }
            }
        }
    };
    if current == ConnectionState::Online {
        slint::spawn_local(check())
            .map_err(|error| slint::PlatformError::Other(error.to_string()))?;
    }

    let window = window.as_weak();
    let follow = async move {
        let mut last = current;
        while state.changed().await.is_ok() {
            let now = *state.borrow_and_update();
            let Some(window) = window.upgrade() else {
                return;
            };
            window.global::<Status<'_>>().set_link(shown(now));
            if now == ConnectionState::Online && last != ConnectionState::Online {
                // The event loop runs as long as the window does.
                let _ = slint::spawn_local(check());
            }
            last = now;
        }
    };
    slint::spawn_local(follow).map_err(|error| slint::PlatformError::Other(error.to_string()))?;
    Ok(())
}
