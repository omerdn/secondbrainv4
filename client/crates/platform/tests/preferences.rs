//! The device's preferences on the real file system of every platform (T8.2.10; `E7`, `UX8`).
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::fs;

use client_core::preferences::{DevicePreferences, Theme};
use client_platform::folders::Folders;

#[test]
fn the_system_names_a_place() {
    let folders = Folders::of_system().unwrap();
    assert!(folders.preferences().is_absolute());
    assert!(folders.data.ends_with("Routune"));
}

#[test]
fn a_choice_survives_a_restart() {
    let folder = tempfile::tempdir().unwrap();
    // Not there before the first choice.
    let file = Folders::inside(folder.path().join("new")).preferences();
    DevicePreferences::load(Some(file.clone())).update(|it| it.theme = Theme::Evening);
    let again = DevicePreferences::load(Some(file.clone()));
    assert_eq!(again.current().theme, Theme::Evening);
    // Replacing an existing file is what differs between systems.
    again.update(|it| it.theme = Theme::Automatic);
    let again = DevicePreferences::load(Some(file.clone()));
    assert_eq!(again.current().theme, Theme::Automatic);
    assert_eq!(fs::read_dir(file.parent().unwrap()).unwrap().count(), 1);
}
