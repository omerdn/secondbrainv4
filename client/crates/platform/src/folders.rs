//! Where the app keeps its files. Only the device's preferences and the log are written; the user's
//! data never is (ADR-0003).

use std::env;
use std::path::{Path, PathBuf};

const NAME: &str = "Routune";

/// The app's own folders. They may not exist yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Folders {
    /// Kept between versions.
    pub data: PathBuf,
    /// The log files (`crate::logs`).
    pub logs: PathBuf,
}

impl Folders {
    /// The places the system intends for them, if it names any. Android tells them only to the
    /// activity: [`Folders::inside`].
    pub fn of_system() -> Option<Self> {
        let folders = if cfg!(target_os = "windows") {
            Self::inside(Path::new(&env::var_os("LOCALAPPDATA")?).join(NAME))
        } else {
            // On iOS the home folder is the app's own container.
            let library = env::home_dir()?.join("Library");
            let data = library.join("Application Support").join(NAME);
            if cfg!(target_os = "ios") {
                Self::inside(data)
            } else {
                Self {
                    data,
                    logs: library.join("Logs").join(NAME),
                }
            }
        };
        folders.data.is_absolute().then_some(folders)
    }

    /// Everything below one folder that belongs to the app.
    pub fn inside(data: PathBuf) -> Self {
        let logs = data.join("logs");
        Self { data, logs }
    }

    /// The file of `client_core::preferences`.
    pub fn preferences(&self) -> PathBuf {
        self.data.join("preferences.json")
    }
}
