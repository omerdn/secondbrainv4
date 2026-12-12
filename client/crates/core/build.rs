//! Turns `locales/*.json` into the static tables of `i18n::texts` (T8.2.7). A key that one language
//! lacks, an empty text or a different placeholder stops the build.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;
use std::{env, error, fs};

use serde_json::Value;

/// The languages, the default first; `Language` has the same order.
const LANGUAGES: [&str; 2] = ["tr", "en"];

#[derive(Debug)]
enum Entry {
    Plain(String),
    /// From `<key>_one` and `<key>_other`.
    Plural {
        one: String,
        other: String,
    },
    List(Vec<String>),
}

type Catalog = BTreeMap<String, Entry>;

fn main() -> Result<(), Box<dyn error::Error>> {
    println!("cargo::rerun-if-changed=locales");
    let mut catalogs = Vec::new();
    for language in LANGUAGES {
        let path = format!("locales/{language}.json");
        let json: Value = serde_json::from_str(&fs::read_to_string(&path)?)?;
        let mut catalog = Catalog::new();
        collect(&json, "", &mut catalog).map_err(|error| format!("{path}: {error}"))?;
        catalogs.push((path, catalog));
    }

    let mut problems = Vec::new();
    let (first_path, first) = &catalogs[0];
    for (path, catalog) in &catalogs[1..] {
        for (key, entry) in first {
            match catalog.get(key) {
                None => problems.push(format!("{path}: `{key}` is missing")),
                Some(other) if shape(entry) != shape(other) => problems.push(format!(
                    "`{key}`: {first_path} has {:?}, {path} has {:?}",
                    shape(entry),
                    shape(other)
                )),
                Some(_) => {}
            }
        }
        for key in catalog.keys().filter(|key| !first.contains_key(*key)) {
            problems.push(format!("{first_path}: `{key}` is missing"));
        }
    }
    for problem in &problems {
        // Cargo fails the build and shows each one on its own line.
        println!("cargo::error={problem}");
    }

    let mut code = String::new();
    let count = first.len();
    let keys: Vec<_> = first.keys().collect();
    writeln!(code, "static KEYS: [&str; {count}] = {keys:?};")?;
    writeln!(
        code,
        "static TEXTS: [[Entry; {count}]; {}] = [",
        LANGUAGES.len()
    )?;
    for (_, catalog) in &catalogs {
        writeln!(code, "[")?;
        for entry in catalog.values() {
            match entry {
                Entry::List(items) => writeln!(code, "Entry::List(&{items:?}),")?,
                entry => writeln!(code, "Entry::{entry:?},")?,
            }
        }
        writeln!(code, "],")?;
    }
    writeln!(code, "];")?;
    fs::write(Path::new(&env::var("OUT_DIR")?).join("texts.rs"), code)?;
    Ok(())
}

/// Adds everything below `value` under its full key.
fn collect(value: &Value, key: &str, catalog: &mut Catalog) -> Result<(), String> {
    let entry = match value {
        Value::String(text) => Entry::Plain(checked(key, text)?),
        Value::Array(items) => Entry::List(
            items
                .iter()
                .map(|item| checked(key, item.as_str().unwrap_or_default()))
                .collect::<Result<_, _>>()?,
        ),
        Value::Object(children) => {
            for (name, child) in children {
                let path = if key.is_empty() {
                    name.clone()
                } else {
                    format!("{key}.{name}")
                };
                if let Some(base) = path.strip_suffix("_one") {
                    let other = children.get(&format!("{}_other", name.trim_end_matches("_one")));
                    let text = |value: Option<&Value>| {
                        checked(&path, value.and_then(Value::as_str).unwrap_or_default())
                    };
                    let plural = Entry::Plural {
                        one: text(Some(child))?,
                        other: text(other)?,
                    };
                    insert(catalog, base, plural)?;
                } else if let Some(base) = name.strip_suffix("_other") {
                    if !children.contains_key(&format!("{base}_one")) {
                        return Err(format!("`{path}` has no `_one`"));
                    }
                } else {
                    collect(child, &path, catalog)?;
                }
            }
            return Ok(());
        }
        _ => return Err(format!("`{key}` is not a text")),
    };
    insert(catalog, key, entry)
}

fn insert(catalog: &mut Catalog, key: &str, entry: Entry) -> Result<(), String> {
    match catalog.insert(key.to_owned(), entry) {
        None => Ok(()),
        Some(_) => Err(format!("`{key}` is there twice")),
    }
}

fn checked(key: &str, text: &str) -> Result<String, String> {
    if text.trim().is_empty() {
        return Err(format!("`{key}` is empty"));
    }
    Ok(text.to_owned())
}

/// What must be equal in every language: the kind of text and its placeholders.
fn shape(entry: &Entry) -> (&'static str, usize, Vec<Vec<&str>>) {
    match entry {
        Entry::Plain(text) => ("a text", 1, vec![placeholders(text)]),
        // `one` may leave the number out: "Yesterday".
        Entry::Plural { one, other } => {
            let mut one = placeholders(one);
            one.retain(|name| *name != "count");
            ("a plural", 2, vec![one, placeholders(other)])
        }
        Entry::List(items) => (
            "a list",
            items.len(),
            items.iter().map(|item| placeholders(item)).collect(),
        ),
    }
}

fn placeholders(text: &str) -> Vec<&str> {
    let mut names: Vec<_> = text
        .split("{{")
        .skip(1)
        .filter_map(|rest| rest.split_once("}}"))
        .map(|(name, _)| name)
        .collect();
    names.sort_unstable();
    names
}
