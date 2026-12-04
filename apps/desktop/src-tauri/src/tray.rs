//! The menu bar (macOS) / system tray (Windows, Linux) entry: today at a glance (T7.3.2).
//!
//! The web app reads Today as the signed-in user (V9: only what they see) and hands the lines
//! to [`set_tray_glance`]; the shell only draws them. A click on a task opens the main window
//! and emits [`OPEN_EVENT`] with the task's in-app path. Signed out, the menu has no tasks.

use std::sync::Mutex;

use serde::Deserialize;
use tauri::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Emitter, Manager, Runtime};

/// Id of the one tray icon.
pub const TRAY_ID: &str = "glance";
/// Event to the web app: open this in-app path.
pub const OPEN_EVENT: &str = "tray-open";
const OPEN_ID: &str = "open";
const QUIT_ID: &str = "quit";
const ITEM_PREFIX: &str = "item:";
/// Lines beyond this are cut (menus are not lists).
pub const MAX_ITEMS: usize = 8;

/// One line of the menu: a task with the in-app path it opens.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct TrayItem {
    pub label: String,
    pub path: String,
}

/// What the web app shows in the menu bar, already translated.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct TrayGlance {
    /// Short text next to the icon on macOS (e.g. "2/5"); `None` shows the icon alone.
    pub title: Option<String>,
    /// First, disabled line (e.g. "Bugün · Rutinler 2/5").
    pub header: Option<String>,
    pub items: Vec<TrayItem>,
    pub open_label: String,
    pub quit_label: String,
}

impl TrayGlance {
    /// The menu before the web app has said anything (signed out or still loading).
    #[must_use]
    pub fn empty() -> Self {
        Self {
            title: None,
            header: None,
            items: Vec::new(),
            open_label: "Routune'u aç".into(),
            quit_label: "Çık".into(),
        }
    }
}

/// Paths of the task lines currently in the menu, by position.
#[derive(Default)]
pub struct TrayPaths(Mutex<Vec<String>>);

/// One menu entry as (id, label, enabled); `None` is a separator.
pub type Entry = Option<(String, String, bool)>;

/// The entries of `glance`, in order. Pure.
#[must_use]
pub fn entries(glance: &TrayGlance) -> Vec<Entry> {
    let mut out = Vec::new();
    if let Some(header) = &glance.header {
        out.push(Some(("header".to_owned(), header.clone(), false)));
    }
    for (i, item) in glance.items.iter().take(MAX_ITEMS).enumerate() {
        out.push(Some((
            format!("{ITEM_PREFIX}{i}"),
            item.label.clone(),
            true,
        )));
    }
    if !out.is_empty() {
        out.push(None);
    }
    out.push(Some((OPEN_ID.to_owned(), glance.open_label.clone(), true)));
    out.push(Some((QUIT_ID.to_owned(), glance.quit_label.clone(), true)));
    out
}

/// What a click on menu entry `id` does. Pure.
#[derive(Debug, PartialEq, Eq)]
pub enum Click {
    Open,
    Quit,
    Path(String),
    Nothing,
}

#[must_use]
pub fn click(id: &str, paths: &[String]) -> Click {
    match id {
        OPEN_ID => Click::Open,
        QUIT_ID => Click::Quit,
        _ => id
            .strip_prefix(ITEM_PREFIX)
            .and_then(|n| n.parse::<usize>().ok())
            .and_then(|n| paths.get(n))
            .map_or(Click::Nothing, |path| Click::Path(path.clone())),
    }
}

fn build_menu<R: Runtime>(app: &AppHandle<R>, glance: &TrayGlance) -> tauri::Result<Menu<R>> {
    let menu = Menu::new(app)?;
    for entry in entries(glance) {
        match entry {
            Some((id, label, enabled)) => {
                menu.append(&MenuItem::with_id(app, id, label, enabled, None::<&str>)?)?;
            }
            None => menu.append(&PredefinedMenuItem::separator(app)?)?,
        }
    }
    Ok(menu)
}

fn on_menu<R: Runtime>(app: &AppHandle<R>, event: &MenuEvent) {
    let paths = app
        .state::<TrayPaths>()
        .0
        .lock()
        .map(|p| p.clone())
        .unwrap_or_default();
    match click(event.id().as_ref(), &paths) {
        Click::Open => crate::show_main_window(app),
        Click::Quit => app.exit(0),
        Click::Path(path) => {
            crate::show_main_window(app);
            let _ = app.emit(OPEN_EVENT, path);
        }
        Click::Nothing => {}
    }
}

/// Creates the tray icon with the signed-out menu (call from `setup`).
///
/// # Errors
/// When the OS refuses the icon or menu.
pub fn create<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
    app.manage(TrayPaths::default());
    let menu = build_menu(app, &TrayGlance::empty())?;
    let mut builder = TrayIconBuilder::with_id(TRAY_ID)
        .tooltip("Routune")
        .menu(&menu)
        .show_menu_on_left_click(true)
        .on_menu_event(|app, event| on_menu(app, &event));
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}

/// Replaces the menu with `glance` (T7.3.2).
#[tauri::command]
pub fn set_tray_glance<R: Runtime>(app: AppHandle<R>, glance: TrayGlance) -> Result<(), String> {
    let Some(tray) = app.tray_by_id(TRAY_ID) else {
        return Ok(());
    };
    let menu = build_menu(&app, &glance).map_err(|e| e.to_string())?;
    tray.set_menu(Some(menu)).map_err(|e| e.to_string())?;
    #[cfg(target_os = "macos")]
    tray.set_title(glance.title.as_deref())
        .map_err(|e| e.to_string())?;
    if let Ok(mut paths) = app.state::<TrayPaths>().0.lock() {
        *paths = glance
            .items
            .iter()
            .take(MAX_ITEMS)
            .map(|i| i.path.clone())
            .collect();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn glance(n: usize) -> TrayGlance {
        TrayGlance {
            title: Some("1/2".into()),
            header: Some("Bugün".into()),
            items: (0..n)
                .map(|i| TrayItem {
                    label: format!("Görev {i}"),
                    path: format!("/tasks/{i}"),
                })
                .collect(),
            open_label: "Aç".into(),
            quit_label: "Çık".into(),
        }
    }

    #[test]
    fn signed_out_menu_only_opens_and_quits() {
        let ids: Vec<String> = entries(&TrayGlance::empty())
            .into_iter()
            .flatten()
            .map(|(id, _, _)| id)
            .collect();
        assert_eq!(ids, ["open", "quit"]);
    }

    #[test]
    fn tasks_come_after_a_disabled_header_and_are_capped() {
        let all = entries(&glance(20));
        assert_eq!(all[0], Some(("header".into(), "Bugün".into(), false)));
        let items = all
            .iter()
            .flatten()
            .filter(|(id, _, _)| id.starts_with(ITEM_PREFIX))
            .count();
        assert_eq!(items, MAX_ITEMS);
        assert!(all.contains(&None), "a separator before open and quit");
    }

    #[test]
    fn clicks_map_to_actions_and_paths() {
        let paths = vec!["/tasks/a".to_owned(), "/tasks/b".to_owned()];
        assert_eq!(click("open", &paths), Click::Open);
        assert_eq!(click("quit", &paths), Click::Quit);
        assert_eq!(click("item:1", &paths), Click::Path("/tasks/b".into()));
        assert_eq!(click("item:9", &paths), Click::Nothing);
        assert_eq!(click("header", &paths), Click::Nothing);
        assert_eq!(click("item:x", &paths), Click::Nothing);
    }
}
