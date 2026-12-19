//! The desktop keeps the image in the user's downloads.

use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};

use super::ShareError;

/// Writes the image into the downloads folder under a name not taken yet.
pub(super) fn save(png: &[u8], name: &str) -> Result<PathBuf, ShareError> {
    let folder = downloads().ok_or(ShareError::Failed)?;
    std::fs::create_dir_all(&folder).map_err(|_| ShareError::Failed)?;
    write_new(&folder, name, png)
}

fn downloads() -> Option<PathBuf> {
    let home = if cfg!(target_os = "windows") {
        PathBuf::from(std::env::var_os("USERPROFILE")?)
    } else {
        std::env::home_dir()?
    };
    Some(home.join("Downloads"))
}

/// `name.png`, else `name (2).png` and so on; never over an existing file.
fn write_new(folder: &Path, name: &str, png: &[u8]) -> Result<PathBuf, ShareError> {
    for number in 1..100 {
        let file = if number == 1 {
            format!("{name}.png")
        } else {
            format!("{name} ({number}).png")
        };
        let path = folder.join(file);
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(mut opened) => {
                opened.write_all(png).map_err(|_| ShareError::Failed)?;
                return Ok(path);
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(error) => {
                tracing::warn!(%error, "the image could not be saved");
                return Err(ShareError::Failed);
            }
        }
    }
    Err(ShareError::Failed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn oz2_an_image_never_replaces_another() {
        let folder = tempfile::tempdir().unwrap();
        let first = write_new(folder.path(), "routune-week-2026-12-07", b"one").unwrap();
        let second = write_new(folder.path(), "routune-week-2026-12-07", b"two").unwrap();
        assert!(first.ends_with("routune-week-2026-12-07.png"));
        assert!(second.ends_with("routune-week-2026-12-07 (2).png"));
        assert_eq!(std::fs::read(first).unwrap(), b"one");
    }
}
