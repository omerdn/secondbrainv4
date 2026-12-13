//! Texts in `.slint` files (T8.2.7): every key exists, and the language changes while the window is
//! open.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::fs;
use std::path::Path;

use client_core::contracts::identity::CurrentUser;
use client_core::i18n::{Key, Localization};
use client_ui::shell::values::Dates;
use client_ui::shell::{AppWindow, TextValue, Texts};
use i_slint_backend_testing::ElementHandle;
use slint::{ComponentHandle, ModelRc, VecModel};

/// Every use of `Texts` in `source`, as function and first argument.
fn uses(source: &str) -> Vec<(&str, &str)> {
    source
        .split("Texts.")
        .skip(1)
        .filter_map(|rest| rest.split_once('('))
        // `Texts.language` is no function.
        .filter(|(function, _)| function.chars().all(|c| c.is_ascii_alphabetic() || c == '-'))
        .map(|(function, rest)| {
            let end = rest.find([',', ')']).unwrap_or(rest.len());
            (function.trim(), rest[..end].trim())
        })
        .collect()
}

fn check(function: &str, argument: &str) -> Result<(), String> {
    // These change a text they are given.
    if ["upper", "initials"].contains(&function) {
        return Ok(());
    }
    let name = argument
        .strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"'))
        .ok_or_else(|| format!("{argument}: write the key out"))?;
    let key = Key::find(name).ok_or_else(|| format!("{name}: no such text"))?;
    match function {
        "t" | "fill" if key.is_plural() => Err(format!("{name}: use Texts.count")),
        "count" if !key.is_plural() => Err(format!("{name}: has no plural")),
        "t" | "fill" | "count" => Ok(()),
        _ => Err(format!("Texts.{function}: unknown")),
    }
}

#[test]
fn every_key_in_the_screens_exists() {
    let mut open = vec![Path::new(env!("CARGO_MANIFEST_DIR")).join("../ui/slint")];
    let mut found = 0;
    let mut problems = Vec::new();
    while let Some(directory) = open.pop() {
        for entry in fs::read_dir(directory).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                open.push(path);
            } else if path.extension().is_some_and(|it| it == "slint")
                && path.file_name().is_some_and(|it| it != "texts.slint")
            {
                for (function, argument) in uses(&fs::read_to_string(&path).unwrap()) {
                    found += 1;
                    if let Err(problem) = check(function, argument) {
                        problems.push(format!("{}: {problem}", path.display()));
                    }
                }
            }
        }
    }
    assert!(found > 0);
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn the_check_sees_mistakes() {
    let source = r#"a: Texts.t("nav.today"); b: Texts.t("nav.tody"); c: Texts.t(root.key);
        d: Texts.t("tasks.wasDue"); e: Texts.count("nav.today", 1, []);"#;
    let results: Vec<_> = uses(source)
        .into_iter()
        .map(|(function, argument)| check(function, argument).is_ok())
        .collect();
    assert_eq!(results, [true, false, false, false, false]);
}

fn account(locale: &str) -> CurrentUser {
    serde_json::from_value(serde_json::json!({
        "id": "0198f0a0-0000-7000-8000-000000000001",
        "email": "ada@example.com",
        "username": "ada",
        "display_name": "ada",
        "avatar_url": null,
        "timezone": "Europe/Istanbul",
        "locale": locale,
        "date_format": "yyyy-mm-dd",
        "created_at": "2026-12-01T00:00:00Z",
        "email_verified": true,
    }))
    .unwrap()
}

#[test]
fn the_language_changes_while_the_window_is_open() {
    i_slint_backend_testing::init_integration_test_with_system_time();
    let localization = Localization::new(&["tr-TR".to_owned()]);
    let window = client_app::window(localization.current()).unwrap();
    client_app::follow(&window, &localization).unwrap();
    let shows = |window: &AppWindow, text: &str| {
        ElementHandle::find_by_accessible_label(window, text).count() == 1
    };
    assert!(shows(&window, "Görevler"));

    localization.follow(Some(&account("en")));
    let handle = window.clone_strong();
    slint::spawn_local(async move {
        // The listener was started first and has had its turn.
        assert!(shows(&handle, "Tasks"));
        assert!(!shows(&handle, "Görevler"));
        slint::quit_event_loop().unwrap();
    })
    .unwrap();
    slint::run_event_loop_until_quit().unwrap();
    assert!(shows(&window, "Tasks"));
    assert_eq!(window.global::<Dates<'_>>().get_format(), "yyyy-mm-dd");

    // Placeholders and plurals work from a screen as well.
    let texts = window.global::<Texts<'_>>();
    let values = ModelRc::new(VecModel::from(vec![TextValue {
        name: "title".into(),
        value: "Report".into(),
    }]));
    assert!(
        texts
            .invoke_fill("board.openCard".into(), values)
            .contains("Report")
    );
    let late = |days| texts.invoke_count("tasks.wasDue".into(), days, ModelRc::default());
    assert_ne!(late(1), late(2));
}
