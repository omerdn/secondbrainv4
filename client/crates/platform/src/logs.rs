//! The app's log on this device (T8.2.10). It is sent nowhere; the user can hand it over.
//!
//! Only our own crates write to it: libraries may log addresses and headers. Our lines carry no
//! titles, addresses or tokens (ARCHITECTURE §15); `crates/app/tests/log_lines.rs` lists the
//! fields that are allowed.

use std::fs::{self, File};
use std::io::{self, Write};
use std::panic::{self, PanicHookInfo};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread;

use client_core::VERSION;
use client_core::clock::{Clock, SystemClock};
use tracing_subscriber::filter::{LevelFilter, Targets};
use tracing_subscriber::fmt::{self, MakeWriter};
use tracing_subscriber::layer::{Layer, SubscriberExt};

const CURRENT: &str = "routune.log";
const LAST_PANIC: &str = "last-panic.txt";
/// `routune.log`, `routune.1.log` and `routune.2.log`, at most this large each.
const FILES: usize = 3;
const FILE_SIZE: u64 = 1024 * 1024;

/// Writes the log into `folder` from now on, and records panics. Once per process.
pub fn start(folder: &Path) -> io::Result<()> {
    let file = RotatingFile::open(folder, FILE_SIZE)?;
    let level = if cfg!(debug_assertions) {
        LevelFilter::DEBUG
    } else {
        LevelFilter::INFO
    };
    // Beginnings of crate names.
    let ours = Targets::new().with_targets([("client_", level), ("feature_", level)]);
    let to_file = fmt::layer()
        .with_ansi(false)
        .with_writer(LogFile(Mutex::new(file)))
        .with_filter(ours.clone());
    let to_terminal = cfg!(debug_assertions).then(|| {
        fmt::layer()
            .with_ansi(false)
            .with_writer(io::stderr)
            .with_filter(ours)
    });
    let subscriber = tracing_subscriber::registry()
        .with(to_file)
        .with(to_terminal);
    tracing::subscriber::set_global_default(subscriber).map_err(io::Error::other)?;

    report_last_panic(folder);
    let record = folder.join(LAST_PANIC);
    let default = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        let text = describe(info);
        // First the file: the log may be what panicked.
        let _ = fs::write(&record, &text);
        tracing::error!(panic = text, "the program panicked");
        // Prints the message with its values.
        if cfg!(debug_assertions) {
            default(info);
        }
    }));
    Ok(())
}

/// Moves the panic of the last run into this run's log, where it is easy to find.
fn report_last_panic(folder: &Path) {
    let record = folder.join(LAST_PANIC);
    if let Ok(panic) = fs::read_to_string(&record) {
        tracing::warn!(panic, "there was a panic in the last run");
        let _ = fs::remove_file(record);
    }
}

/// When, where and, if the program itself contains it word for word, what. A message that was put
/// together at run time may quote the user: slicing a title wrongly prints the title.
fn describe(info: &PanicHookInfo<'_>) -> String {
    let message = info
        .payload()
        .downcast_ref::<&'static str>()
        .unwrap_or(&"(message left out, it contains values)");
    let place = info
        .location()
        .map(|place| format!("{}:{}", place.file(), place.line()))
        .unwrap_or_default();
    format!(
        "{} version {VERSION} at {place} in thread {}: {message}",
        SystemClock.now().to_rfc3339(),
        thread::current().name().unwrap_or("?"),
    )
}

struct LogFile(Mutex<RotatingFile>);

impl<'a> MakeWriter<'a> for LogFile {
    type Writer = Line<'a>;

    fn make_writer(&'a self) -> Self::Writer {
        Line(self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

/// One line; nothing else is written in between.
struct Line<'a>(MutexGuard<'a, RotatingFile>);

impl Write for Line<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Not buffered: the lines before a crash are the interesting ones.
struct RotatingFile {
    folder: PathBuf,
    limit: u64,
    /// `None` only if the file could not be opened again.
    file: Option<File>,
    size: u64,
}

impl RotatingFile {
    fn open(folder: &Path, limit: u64) -> io::Result<Self> {
        fs::create_dir_all(folder)?;
        let mut this = Self {
            folder: folder.to_owned(),
            limit,
            file: None,
            size: 0,
        };
        this.reopen()?;
        Ok(this)
    }

    fn reopen(&mut self) -> io::Result<()> {
        let file = File::options()
            .create(true)
            .append(true)
            .open(self.path(0))?;
        self.size = file.metadata()?.len();
        self.file = Some(file);
        Ok(())
    }

    fn path(&self, age: usize) -> PathBuf {
        self.folder.join(match age {
            0 => CURRENT.to_owned(),
            age => format!("routune.{age}.log"),
        })
    }

    fn write(&mut self, line: &[u8]) -> io::Result<usize> {
        if self.size > 0 && self.size + line.len() as u64 > self.limit {
            // Windows does not rename an open file.
            self.file = None;
            for age in (1..FILES).rev() {
                // The older file does not exist at first.
                let _ = fs::rename(self.path(age - 1), self.path(age));
            }
        }
        if self.file.is_none() {
            self.reopen()?;
        }
        if let Some(file) = &mut self.file {
            file.write_all(line)?;
            self.size += line.len() as u64;
        }
        Ok(line.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_files_give_way_to_new_lines() {
        let folder = tempfile::tempdir().unwrap();
        let read = |name: &str| fs::read_to_string(folder.path().join(name)).unwrap();
        let mut log = RotatingFile::open(folder.path(), 10).unwrap();
        for line in ["one-1\n", "two-2\n", "three\n", "four4\n"] {
            log.write(line.as_bytes()).unwrap();
        }
        assert_eq!(read("routune.log"), "four4\n");
        assert_eq!(read("routune.1.log"), "three\n");
        assert_eq!(read("routune.2.log"), "two-2\n");
        assert_eq!(fs::read_dir(folder.path()).unwrap().count(), FILES);

        // The next run continues the file.
        drop(log);
        let mut log = RotatingFile::open(folder.path(), 10).unwrap();
        log.write(b"abc\n").unwrap();
        assert_eq!(read("routune.log"), "four4\nabc\n");
    }
}
