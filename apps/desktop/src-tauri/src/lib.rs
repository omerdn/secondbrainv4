//! Tauri 2 desktop shell around the client's web build (ADR-0002, ADR-0020, T4.1.1).
//!
//! The web app keeps its session token in the OS secure storage through the
//! `session_token_*` commands (macOS Keychain, Windows Credential Manager, Linux Secret
//! Service) and opens `/ws` through the WebSocket plugin, which can send the bearer header.
//! On launch a released build checks GitHub Releases for a signed update and installs it
//! (ADR-0023, T7.4.3).
//! `routune://` links open the running app and route inside it (T4.1.5). The menu bar shows
//! today at a glance (T7.3.2, [`tray`]).

use tauri::Manager;

mod tray;

/// Keychain service and account of the session token.
const SERVICE: &str = "app.secondbrain.desktop";
const ACCOUNT: &str = "session-token";

fn entry() -> Result<keyring::Entry, String> {
    keyring::Entry::new(SERVICE, ACCOUNT).map_err(|err| err.to_string())
}

/// The stored session token, if any.
#[tauri::command]
fn session_token_get() -> Result<Option<String>, String> {
    match entry()?.get_password() {
        Ok(token) => Ok(Some(token)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(err) => Err(err.to_string()),
    }
}

/// Stores the session token, replacing any previous one.
#[tauri::command]
fn session_token_set(token: String) -> Result<(), String> {
    entry()?.set_password(&token).map_err(|err| err.to_string())
}

/// Forgets the session token (sign-out); a missing token is not an error.
#[tauri::command]
fn session_token_clear() -> Result<(), String> {
    match entry()?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(err) => Err(err.to_string()),
    }
}

/// Brings the main window to the front, e.g. after a click on a notification (T4.1.2).
#[tauri::command]
fn focus_main_window(app: tauri::AppHandle) {
    show_main_window(&app);
}

fn show_main_window<R: tauri::Runtime>(app: &tauri::AppHandle<R>) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

/// Version of builds made without a release tag (`tauri dev`, local `tauri build`); the
/// release workflow writes the tag's version into `tauri.conf.json`.
const UNRELEASED: &str = "0.0.0";

/// Whether this build may update itself from GitHub Releases (T7.4.3). A local build is
/// always "older" than the latest release, so with the updater it would replace itself with
/// the production build on its first launch.
fn self_updates(version: &str) -> bool {
    version != UNRELEASED
}

/// Builds and runs the desktop app.
pub fn run() {
    let context = tauri::generate_context!();
    let updates = self_updates(&context.package_info().version.to_string());
    let builder = tauri::Builder::default()
        // First: a second launch (e.g. a clicked routune:// link on Windows/Linux) hands its
        // arguments to the running app instead of opening another window.
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
            show_main_window(app);
        }))
        .plugin(tauri_plugin_deep_link::init())
        .setup(|app| {
            // T7.3.2: today at a glance in the menu bar / system tray.
            tray::create(app.handle())?;
            // macOS registers the scheme from the bundle; Windows and Linux at runtime.
            #[cfg(any(windows, target_os = "linux"))]
            {
                use tauri_plugin_deep_link::DeepLinkExt;
                app.deep_link().register_all()?;
            }
            Ok(())
        })
        .plugin(tauri_plugin_websocket::init());
    // Without the plugin the web app's update check fails and it keeps running (`desktop-update`).
    let builder = if updates {
        builder.plugin(tauri_plugin_updater::Builder::new().build())
    } else {
        builder
    };
    builder
        .plugin(tauri_plugin_process::init())
        // OS notifications for the push channel (T4.1.2, BL3).
        .plugin(tauri_plugin_notification::init())
        .invoke_handler(tauri::generate_handler![
            session_token_get,
            session_token_set,
            session_token_clear,
            focus_main_window,
            tray::set_tray_glance
        ])
        .run(context)
        .expect("error while running the desktop app");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_released_builds_update_themselves() {
        assert!(!self_updates("0.0.0"));
        assert!(self_updates("0.1.2"));
        assert!(self_updates("99.0.0"));
    }
}
