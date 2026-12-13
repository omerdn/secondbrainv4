//! The log file (T8.2.10). One test: the subscriber and the panic hook belong to the process.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::fs;
use std::thread;

use client_platform::logs;

#[test]
fn the_log_keeps_panics_and_nothing_personal() {
    let folder = tempfile::tempdir().unwrap();
    let folder = folder.path().join("logs");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("last-panic.txt"), "the one of yesterday").unwrap();

    logs::start(&folder).unwrap();
    let log = || fs::read_to_string(folder.join("routune.log")).unwrap();
    let record = folder.join("last-panic.txt");
    assert!(log().contains("the one of yesterday"), "{}", log());
    assert!(!record.exists());

    tracing::info!(target: "client_core::api", area = "items", "ours");
    tracing::error!(target: "hyper::client", "s3cret-header");

    // A message put together at run time quotes what the user wrote.
    let title = "s3cret-şirket".to_owned();
    let quoting = thread::Builder::new()
        .name("quoting".to_owned())
        .spawn(move || title[..8].len());
    assert!(quoting.unwrap().join().is_err());
    let text = fs::read_to_string(&record).unwrap();
    assert!(
        text.contains("logs.rs:") && text.contains("quoting"),
        "{text}"
    );
    assert!(!text.contains("s3cret"), "{text}");

    assert!(thread::spawn(|| panic!("a fixed message")).join().is_err());
    let text = fs::read_to_string(&record).unwrap();
    assert!(text.contains("a fixed message"), "{text}");

    let log = log();
    assert!(log.contains("ours") && log.contains("quoting"), "{log}");
    assert!(log.contains("a fixed message"), "{log}");
    assert!(!log.contains("s3cret"), "{log}");
}
