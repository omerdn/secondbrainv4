//! What this device remembers (T8.2.10; PRD `E7`, `UX8`): choices about the look and the filters,
//! never the user's data (ADR-0003). The server does not know them.
//!
//! A new preference is a new field of [`Preferences`]. It holds choices and ids only, no text the
//! user wrote: the file is not encrypted.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::{fs, io};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::sync::watch;
use uuid::Uuid;

/// The theme chosen in the settings (`UX8`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    /// The operating system's.
    #[default]
    System,
    /// Gündüz, the light one.
    Day,
    /// Akşam, the dark one.
    Evening,
    /// By the hour of the device.
    Automatic,
}

/// Everything that is remembered.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Preferences {
    /// The chosen theme.
    pub theme: Theme,
    /// The tags selected in the strip, per user: several people may use one device (`E7`).
    pub selected_tags: BTreeMap<Uuid, BTreeSet<Uuid>>,
    /// The last notebook and page open, per user (`Y6`).
    pub notebooks: BTreeMap<Uuid, crate::notes::Opened>,
}

impl Preferences {
    /// Every field for itself: one that another version wrote differently does not reset the rest.
    fn read(json: &[u8]) -> Result<Self, serde_json::Error> {
        fn field<T: DeserializeOwned + Default>(json: &mut Value, name: &str) -> T {
            json.get_mut(name)
                .and_then(|value| serde_json::from_value(value.take()).ok())
                .unwrap_or_default()
        }
        let mut json: Value = serde_json::from_slice(json)?;
        Ok(Self {
            theme: field(&mut json, "theme"),
            selected_tags: field(&mut json, "selected_tags"),
            notebooks: field(&mut json, "notebooks"),
        })
    }
}

/// Shared handle to the [`Preferences`] and their file; clones refer to the same ones.
#[derive(Debug, Clone)]
pub struct DevicePreferences(Arc<Inner>);

#[derive(Debug)]
struct Inner {
    file: Option<PathBuf>,
    /// Keeps the file in step with `current` when two threads change something.
    writing: Mutex<()>,
    current: watch::Sender<Preferences>,
}

impl DevicePreferences {
    /// Reads `file`, or starts with the defaults when it does not exist or cannot be read. Without
    /// a file the choices last until the app is closed.
    pub fn load(file: Option<PathBuf>) -> Self {
        let preferences = match file.as_deref().map(fs::read) {
            Some(Ok(json)) => Preferences::read(&json).unwrap_or_else(|_| {
                tracing::warn!("the preferences are damaged and start again");
                Preferences::default()
            }),
            Some(Err(error)) if error.kind() != io::ErrorKind::NotFound => {
                tracing::warn!(%error, "the preferences could not be read");
                Preferences::default()
            }
            _ => Preferences::default(),
        };
        Self(Arc::new(Inner {
            file,
            writing: Mutex::default(),
            current: watch::Sender::new(preferences),
        }))
    }

    /// The preferences now.
    pub fn current(&self) -> Preferences {
        self.0.current.borrow().clone()
    }

    /// Follows changes.
    pub fn subscribe(&self) -> watch::Receiver<Preferences> {
        self.0.current.subscribe()
    }

    /// Changes something. It is in the file when this returns, so a choice made right before
    /// closing is kept; the file is tiny and nothing waits for the disk itself.
    pub fn update(&self, change: impl FnOnce(&mut Preferences)) {
        let _writing = self
            .0
            .writing
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let mut next = self.current();
        change(&mut next);
        if next == *self.0.current.borrow() {
            return;
        }
        if let Some(file) = &self.0.file
            && let Err(error) = write(file, &next)
        {
            tracing::warn!(%error, "the preferences could not be stored");
        }
        self.0.current.send_replace(next);
    }
}

/// Replaces the file in one step: an interrupted write leaves the old one.
fn write(file: &Path, preferences: &Preferences) -> io::Result<()> {
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    let new = file.with_extension("new");
    fs::write(&new, serde_json::to_vec_pretty(preferences)?)?;
    fs::rename(&new, file)
}
