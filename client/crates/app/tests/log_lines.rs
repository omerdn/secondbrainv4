//! Every line the client may log (T8.2.10, ARCHITECTURE §15). A title, an address or a token can
//! only get into the log through a field, so the fields are listed here.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::fs;
use std::path::Path;

/// Fields and what they hold. Before adding one: can it ever hold something the user wrote, a path,
/// a query or a token? Log an id or a kind instead.
const ALLOWED: &[&str] = &[
    "area",     // first part of a request's path: `items`
    "code",     // error code of the API
    "error",    // an error whose text is ours or the system's, never an answer of the server
    "event",    // what happened to the connection
    "from",     // connection state
    "key",      // key of a text in the catalogs
    "method",   // HTTP method
    "panic",    // `client_platform::logs` leaves values out
    "platform", // `macos`, `windows`…
    "to",       // connection state
    "took_ms",  // duration
    "version",  // version of the client
];

/// The arguments of every `tracing` macro in `source`.
fn lines(source: &str) -> Vec<&str> {
    let mut found = Vec::new();
    for level in [
        "error!(", "warn!(", "info!(", "debug!(", "trace!(", "event!(",
    ] {
        for (start, _) in source.match_indices(level) {
            let rest = &source[start + level.len()..];
            let (mut depth, mut quoted, mut previous) = (0, false, ' ');
            let end = rest.find(|c| {
                if c == '"' && previous != '\\' {
                    quoted = !quoted;
                }
                previous = c;
                match c {
                    '(' | '[' | '{' if !quoted => depth += 1,
                    ')' | ']' | '}' if !quoted => depth -= 1,
                    _ => {}
                }
                depth < 0
            });
            found.push(&rest[..end.unwrap()]);
        }
    }
    found
}

/// Names of the fields, or what is wrong with the line.
fn fields(line: &str) -> Result<Vec<&str>, String> {
    // Everything before the message, which is a literal without values.
    let (before, message) = line
        .trim()
        .trim_end_matches(',')
        .strip_suffix('"')
        .and_then(|rest| rest.rsplit_once('"'))
        .ok_or_else(|| format!("{line}: ends with a fixed message"))?;
    if message.contains('{') {
        return Err(format!("{line}: a value in the message; make it a field"));
    }
    before
        .split(',')
        .map(str::trim)
        .filter(|field| !field.is_empty())
        .map(|field| {
            let name = field.split('=').next().unwrap_or(field).trim();
            let name = name.trim_start_matches(['%', '?']);
            match name.chars().all(|c| c.is_alphanumeric() || c == '_') {
                true => Ok(name),
                false => Err(format!("{line}: give {field} a name")),
            }
        })
        .collect()
}

fn check(line: &str) -> Result<(), String> {
    match fields(line)?.iter().find(|name| !ALLOWED.contains(name)) {
        Some(name) => Err(format!("{line}: {name} is not an allowed field")),
        None => Ok(()),
    }
}

#[test]
fn log_lines_have_only_allowed_fields() {
    let mut open = vec![Path::new(env!("CARGO_MANIFEST_DIR")).join("..")];
    let (mut found, mut problems) = (0, Vec::new());
    while let Some(folder) = open.pop() {
        for entry in fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                if path.file_name().is_some_and(|name| name != "tests") {
                    open.push(path);
                }
            } else if path.extension().is_some_and(|it| it == "rs") {
                let source = fs::read_to_string(&path).unwrap();
                // The macros of the `log` crate reach neither the file nor this check.
                assert!(
                    !["use tracing::", "instrument", "span!("]
                        .iter()
                        .any(|it| source.contains(it)),
                    "{}: write tracing::warn! or the like",
                    path.display()
                );
                for line in lines(&source) {
                    found += 1;
                    problems.extend(check(line).err());
                }
            }
        }
    }
    assert!(found > 10, "{found}");
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn the_check_sees_mistakes() {
    let source = r#"
        tracing::info!(?event, from = ?self.state(), "connection");
        tracing::warn!(%error, "a (strange] message");
        tracing::warn!(title, "opened");
        tracing::warn!(error = %item.title, email = user.email, "opened");
        tracing::warn!("opened {title}");
        tracing::warn!(%item.title, "opened");
        tracing::warn!("{}", title);
    "#;
    let results: Vec<_> = lines(source)
        .into_iter()
        .map(|line| check(line).is_ok())
        .collect();
    // `info!` comes after `warn!` in `lines`.
    assert_eq!(results, [true, false, false, false, false, false, true]);
}
