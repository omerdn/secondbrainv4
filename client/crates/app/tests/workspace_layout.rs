//! Guards the client's module boundaries (T8.2.1, ARCHITECTURE §3.2 and §4, ADR-0007, ADR-0032).
//!
//! - Crates depend on each other in one direction only; a feature never reaches another feature.
//! - All `.slint` files are compiled in `client-ui`, so the same rule is checked there by folder and
//!   by the `client_ui::<feature>` module a crate uses.
//! - From the server only `contracts` is used, and only by `client-core`.
//! - Platform code and `unsafe` stay in the platform crate and the entry points.
//! - Formatting and lint settings are the server's.

// Test-only file: panicking on unexpected I/O failure is the desired behaviour, including in
// helper functions (clippy's `allow-*-in-tests` only covers `#[test]` bodies).
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use toml::{Table, Value};

/// Every crate outside `features/`, and the workspace crates it may depend on.
/// `*` stands for all features. Adding a line is an architectural change.
const LAYERS: &[(&str, &[&str])] = &[
    ("client-core", &[]),
    ("client-ui", &[]),
    ("client-platform", &["client-core"]),
    ("client-testing", &["client-core"]),
    ("client-editor", &["client-core", "client-ui"]),
    (
        "client-app",
        &[
            "client-core",
            "client-ui",
            "client-platform",
            "client-editor",
            "*",
        ],
    ),
];
/// Tools for tests: every crate may use it, but only as a dev-dependency.
const FOR_TESTS: &str = "client-testing";
const FEATURE_MAY_USE: &[&str] = &["client-core", "client-ui"];

/// Crates that must work without the interface toolkit.
const WITHOUT_SLINT: &[&str] = &["client-core"];

/// Where `unsafe` may be allowed and `target_os` may be read. Generated code is the only `unsafe`
/// in `client-ui` and in the sample windows of tests.
const UNSAFE_ALLOWED: &[&str] = &[
    "crates/platform/",
    "crates/testing/tests/ui.rs",
    "crates/app/src/android.rs",
    "crates/ui/src/lib.rs",
    "crates/ui/tests/charts.rs",
    "crates/ui/tests/components.rs",
    "crates/ui/tests/layers.rs",
    "crates/ui/tests/pickers.rs",
    "crates/ui/tests/steps.rs",
];
const TARGET_OS_ALLOWED: &[&str] = &["crates/platform/", "crates/app/"];

fn client_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("client directory")
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

fn table(path: &Path) -> Table {
    read(path)
        .parse()
        .unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

struct Crate {
    name: String,
    /// Relative to `client/`.
    dir: String,
    manifest: Table,
}

impl Crate {
    fn feature(&self) -> Option<&str> {
        self.dir.strip_prefix("crates/features/")
    }
}

fn crates() -> Vec<Crate> {
    let root = client_dir();
    let mut dirs = Vec::new();
    for parent in ["crates", "crates/features"] {
        for entry in fs::read_dir(root.join(parent)).expect("read crates") {
            let dir = entry.expect("entry").path();
            if dir.join("Cargo.toml").is_file() {
                dirs.push(dir);
            }
        }
    }
    dirs.sort();
    dirs.iter()
        .map(|dir| {
            let manifest = table(&dir.join("Cargo.toml"));
            Crate {
                name: manifest["package"]["name"]
                    .as_str()
                    .expect("name")
                    .to_owned(),
                dir: relative(dir),
                manifest,
            }
        })
        .collect()
}

/// Path relative to `client/`, with forward slashes on every platform.
fn relative(path: &Path) -> String {
    let root = client_dir();
    path.strip_prefix(&root)
        .expect("inside client/")
        .to_string_lossy()
        .replace('\\', "/")
}

/// Files with the extension below `dir` (relative to `client/`), without build output.
fn files(dir: &str, extension: &str) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut open = vec![client_dir().join(dir)];
    while let Some(dir) = open.pop() {
        for entry in fs::read_dir(&dir).expect("read dir") {
            let path = entry.expect("entry").path();
            if path.is_dir() {
                open.push(path);
            } else if path.extension().is_some_and(|found| found == extension) {
                found.push(path);
            }
        }
    }
    found.sort();
    found
}

/// Names of all dependencies: normal, dev and build, also the target specific ones. A renamed
/// dependency counts under its real name.
fn dependencies(manifest: &Table) -> BTreeSet<String> {
    let mut tables = vec![manifest];
    if let Some(Value::Table(targets)) = manifest.get("target") {
        tables.extend(targets.values().filter_map(Value::as_table));
    }
    let mut names = BTreeSet::new();
    for table in tables {
        for kind in ["dependencies", "dev-dependencies", "build-dependencies"] {
            for (key, value) in table
                .get(kind)
                .and_then(Value::as_table)
                .into_iter()
                .flatten()
            {
                let package = value.get("package").and_then(Value::as_str).unwrap_or(key);
                names.insert(package.to_owned());
            }
        }
    }
    names
}

/// Workspace crates that `name` uses although its layer does not allow it.
fn forbidden(name: &str, dependencies: &BTreeSet<String>) -> Vec<String> {
    let allowed: &[&str] = if name.starts_with("feature-") {
        FEATURE_MAY_USE
    } else {
        LAYERS
            .iter()
            .find(|(layer, _)| *layer == name)
            .map(|(_, allowed)| *allowed)
            .unwrap_or(&[])
    };
    dependencies
        .iter()
        .filter(|used| used.starts_with("client-") || used.starts_with("feature-"))
        .filter(|used| *used != FOR_TESTS && !allowed.contains(&used.as_str()))
        .filter(|used| !(used.starts_with("feature-") && allowed.contains(&"*")))
        .cloned()
        .collect()
}

/// Without `//` comments, so that prose may mention what code may not.
fn code(source: &str) -> String {
    source
        .lines()
        .map(|line| line.split("//").next().unwrap_or(""))
        .collect::<Vec<_>>()
        .join("\n")
}

/// First path segments after each `client_ui::`, also inside `{…}`; `client_ui as x` and
/// `use client_ui;` yield `*`, because what follows cannot be checked.
fn ui_modules(source: &str) -> BTreeSet<String> {
    let word = |text: &str| -> String {
        text.trim_start()
            .chars()
            .take_while(|c| c.is_alphanumeric() || *c == '_')
            .collect()
    };
    let source = code(source);
    let mut found = BTreeSet::new();
    for rest in source.split("client_ui").skip(1) {
        let Some(path) = rest.trim_start().strip_prefix("::") else {
            found.insert("*".to_owned());
            continue;
        };
        let Some(group) = path.trim_start().strip_prefix('{') else {
            let name = word(path);
            found.insert(if name.is_empty() {
                "*".to_owned()
            } else {
                name
            });
            continue;
        };
        let (mut depth, mut item) = (0, String::new());
        for c in group.chars() {
            match c {
                '}' if depth == 0 => break,
                ',' if depth == 0 => {
                    found.insert(word(&item));
                    item.clear();
                    continue;
                }
                '{' => depth += 1,
                '}' => depth -= 1,
                _ => {}
            }
            item.push(c);
        }
        found.insert(word(&item));
    }
    found.remove("");
    found
}

/// Files a `.slint` source imports or re-exports.
fn slint_imports(source: &str) -> Vec<String> {
    code(source)
        .split("from")
        .skip(1)
        .filter_map(|rest| rest.trim_start().strip_prefix('"')?.split('"').next())
        .map(str::to_owned)
        .collect()
}

/// `crates/ui/slint/features/<feature>/…` → `<feature>`.
fn slint_feature(path: &str) -> Option<&str> {
    path.strip_prefix("crates/ui/slint/features/")?
        .split('/')
        .next()
}

#[test]
fn crates_are_the_known_layers_and_features() {
    let layers: BTreeSet<&str> = LAYERS.iter().map(|(name, _)| *name).collect();
    let crates = crates();
    let found: BTreeSet<&str> = crates
        .iter()
        .filter(|c| c.feature().is_none())
        .map(|c| c.name.as_str())
        .collect();
    assert_eq!(
        found, layers,
        "client/crates diverged from ARCHITECTURE §3.2"
    );
    for c in &crates {
        let expected = match c.feature() {
            Some(feature) => format!("feature-{feature}"),
            None => c.dir.replace("crates/", "client-"),
        };
        assert_eq!(
            c.name, expected,
            "{}: the package is named after its folder",
            c.dir
        );
    }
}

#[test]
fn dependencies_point_one_way() {
    for c in crates() {
        let used = dependencies(&c.manifest);
        assert_eq!(
            forbidden(&c.name, &used),
            Vec::<String>::new(),
            "{}",
            c.name
        );
        if WITHOUT_SLINT.contains(&c.name.as_str()) {
            let slint: Vec<_> = used.iter().filter(|d| d.contains("slint")).collect();
            assert!(
                slint.is_empty(),
                "{} must not depend on Slint: {slint:?}",
                c.name
            );
        }
    }
}

#[test]
fn test_tools_stay_out_of_the_application() {
    for c in crates() {
        let mut shipped = c.manifest.clone();
        shipped.remove("dev-dependencies");
        assert!(
            !dependencies(&shipped).contains(FOR_TESTS),
            "{} ships {FOR_TESTS}",
            c.name
        );
    }
}

/// The client knows the server's wire format, not its logic or database (T8.2.2).
#[test]
fn only_contracts_comes_from_the_server() {
    let root = client_dir();
    let workspace = table(&root.join("Cargo.toml"));
    for (name, value) in workspace["workspace"]["dependencies"].as_table().unwrap() {
        if let Some(path) = value.get("path").and_then(Value::as_str) {
            let inside = root.join(path).canonicalize().unwrap().starts_with(&root);
            assert!(
                inside || name == "contracts",
                "{name} comes from outside client/"
            );
        }
    }
    for c in crates() {
        // All paths are in the workspace manifest, so the check above sees every one.
        assert!(
            !read(&root.join(&c.dir).join("Cargo.toml")).contains("path = \".."),
            "{}",
            c.name
        );
        let uses = dependencies(&c.manifest).contains("contracts");
        assert!(
            !uses || c.name == "client-core",
            "{} must use client_core::contracts",
            c.name
        );
    }
}

#[test]
fn features_use_only_their_own_generated_types() {
    let crates = crates();
    let features: BTreeSet<&str> = crates.iter().filter_map(Crate::feature).collect();
    for c in crates.iter().filter(|c| c.name != "client-app") {
        for file in files(&c.dir, "rs") {
            for module in ui_modules(&read(&file)) {
                let foreign = features.contains(module.as_str()) && c.feature() != Some(&module);
                assert!(
                    !foreign && module != "shell" && module != "*",
                    "{} may not use client_ui::{module}",
                    relative(&file)
                );
            }
        }
    }
}

#[test]
fn screens_do_not_import_other_features() {
    for file in files("crates/ui/slint", "slint") {
        let from = relative(&file);
        for import in slint_imports(&read(&file)) {
            // Built-in widgets, libraries, and the file the build writes.
            if import.starts_with("std-") || import.starts_with('@') || import == "theme.slint" {
                continue;
            }
            let target = file.parent().unwrap().join(&import).canonicalize();
            let target = relative(&target.unwrap_or_else(|_| panic!("{from}: {import} not found")));
            // Only the window puts features together.
            let allowed = match slint_feature(&target) {
                Some(feature) => {
                    slint_feature(&from) == Some(feature) || from == "crates/ui/slint/app.slint"
                }
                None => true,
            };
            assert!(allowed, "{from} may not import {target}");
        }
    }
}

#[test]
fn platform_code_and_unsafe_stay_in_their_place() {
    let within = |path: &str, places: &[&str]| places.iter().any(|place| path.starts_with(place));
    for file in files("crates", "rs") {
        let path = relative(&file);
        let source = code(&read(&file));
        if path != "crates/app/tests/workspace_layout.rs" {
            assert!(
                !source.contains("unsafe") || within(&path, UNSAFE_ALLOWED),
                "{path} may not contain or allow unsafe code"
            );
            assert!(
                !source.contains("target_os") || within(&path, TARGET_OS_ALLOWED),
                "{path} may not read target_os; put it behind client-platform"
            );
        }
    }
}

#[test]
fn settings_match_the_server() {
    let client = client_dir();
    let server = client.join("../server");
    for file in ["rustfmt.toml", "clippy.toml"] {
        assert_eq!(read(&client.join(file)), read(&server.join(file)), "{file}");
    }

    let ours = table(&client.join("Cargo.toml"));
    let theirs = table(&server.join("Cargo.toml"));
    let mut lints = theirs["workspace"]["lints"].clone();
    lints["rust"]["unsafe_code"] = Value::from("deny");
    assert_eq!(ours["workspace"]["lints"], lints);
    for key in ["edition", "rust-version", "license", "publish"] {
        assert_eq!(
            ours["workspace"]["package"][key],
            theirs["workspace"]["package"][key]
        );
    }

    for c in crates() {
        assert_eq!(
            c.manifest["lints"]["workspace"],
            Value::from(true),
            "{}",
            c.name
        );
        for key in ["edition", "rust-version", "license", "publish", "version"] {
            let inherited = c.manifest["package"][key].get("workspace");
            assert_eq!(inherited, Some(&Value::from(true)), "{}: {key}", c.name);
        }
    }
}

// The rules themselves: one feature alone cannot show that they catch a violation.

#[test]
fn rule_rejects_dependencies_against_the_direction() {
    let used = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<BTreeSet<_>>();
    assert_eq!(
        forbidden("feature-tasks", &used(&["client-ui", "feature-goals"])),
        ["feature-goals"]
    );
    assert_eq!(
        forbidden("feature-tasks", &used(&["client-app"])),
        ["client-app"]
    );
    assert_eq!(
        forbidden("client-core", &used(&["client-ui", "serde"])),
        ["client-ui"]
    );
    assert_eq!(
        forbidden("client-ui", &used(&["client-core"])),
        ["client-core"]
    );
    assert!(forbidden("client-app", &used(&["feature-tasks", "client-core"])).is_empty());
}

#[test]
fn rule_sees_every_kind_of_dependency() {
    let manifest: Table = r#"
        [dev-dependencies]
        feature-goals.workspace = true
        [target.'cfg(unix)'.dependencies]
        other = { package = "feature-routines", path = "../routines" }
    "#
    .parse()
    .unwrap();
    let names: Vec<String> = dependencies(&manifest).into_iter().collect();
    assert_eq!(names, ["feature-goals", "feature-routines"]);
}

#[test]
fn rule_reads_the_modules_a_source_uses() {
    let modules = |source: &str| ui_modules(source).into_iter().collect::<Vec<_>>();
    assert_eq!(
        modules("use client_ui::tasks::{TaskRow, TasksModel};"),
        ["tasks"]
    );
    assert_eq!(
        modules("use client_ui::{tasks::{A, B}, goals, theme::X};"),
        ["goals", "tasks", "theme"]
    );
    assert_eq!(modules("fn f(x: &client_ui::goals::Row) {}"), ["goals"]);
    assert_eq!(modules("use client_ui as ui;"), ["*"]);
    assert_eq!(modules("use client_ui::*;"), ["*"]);
    assert!(modules("// client_ui::goals is off limits").is_empty());
    assert_eq!(
        slint_imports(r#"import { A } from "../goals/goals.slint";"#),
        ["../goals/goals.slint"]
    );
}
