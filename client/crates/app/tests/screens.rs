//! The whole window without a screen (T8.2.8): what it says and how it looks.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use client_core::i18n::{Language, Locale};
use client_testing::ui;

#[test]
fn the_shell_speaks_the_language_of_the_account() {
    ui::start();
    let english = Locale {
        language: Language::English,
        ..Locale::default()
    };
    let window = client_app::window(english).unwrap();
    ui::element(&window, "Tasks");
}

#[test]
fn the_shell_looks_as_agreed() {
    ui::start();
    let window = client_app::window(Locale::default()).unwrap();
    // Not the real one: the picture must survive a release.
    window.set_version("1.2.3".into());
    ui::assert_screenshots(&window, env!("CARGO_MANIFEST_DIR"), "shell");
}

/// `UX6`: a window over the app on a wide screen, the whole screen on a narrow one (T8.4.5).
#[test]
fn the_settings_look_as_agreed() {
    use client_ui::settings::{Choice, ModuleRow, Settings};
    use slint::{ComponentHandle, ModelRc, VecModel};

    ui::start();
    let window = client_app::window(Locale::default()).unwrap();
    let settings = window.global::<Settings<'_>>();
    settings.set_username("ada".into());
    settings.set_version("1.2.3".into());
    settings.set_modules(ModelRc::new(VecModel::from(vec![
        ModuleRow {
            key: "budget".into(),
            enabled: true,
        },
        ModuleRow {
            key: "calories".into(),
            enabled: false,
        },
    ])));
    settings.set_date_formats(ModelRc::new(VecModel::from(vec![Choice {
        text: "GG.AA.YYYY".into(),
        ..Choice::default()
    }])));
    settings.set_date_format(0);
    settings.set_open(true);
    ui::assert_screenshots(&window, env!("CARGO_MANIFEST_DIR"), "settings");
}

/// `UX5`: an object's people, links, activity and why, a window on a wide screen and the whole
/// screen on a narrow one (T8.4.6).
#[test]
fn sharing_looks_as_agreed() {
    use client_ui::sharing::{ActivityRow, LinkRow, MemberRow, PendingRow, ReasonRow, Sharing};
    use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

    ui::start();
    let window = client_app::window(Locale::default()).unwrap();
    let sharing = window.global::<Sharing<'_>>();
    sharing.set_title("Kitap oku".into());
    sharing.set_members(ModelRc::new(VecModel::from(vec![
        MemberRow {
            name: "ada".into(),
            you: true,
            owner: true,
            ..MemberRow::default()
        },
        MemberRow {
            name: "grace".into(),
            assignee: true,
            removable: true,
            heir: true,
            ..MemberRow::default()
        },
    ])));
    sharing.set_pending(ModelRc::new(VecModel::from(vec![PendingRow {
        name: "linus".into(),
        role: "watcher".into(),
    }])));
    sharing.set_can_invite(true);
    sharing.set_links(ModelRc::new(VecModel::from(vec![LinkRow {
        kind: "goal".into(),
        title: "Maraton".into(),
        removable: true,
    }])));
    sharing.set_can_link(true);
    sharing.set_activity(ModelRc::new(VecModel::from(vec![ActivityRow {
        kind: "created".into(),
        you: true,
        title: "Kitap oku".into(),
        when: "17.12.2026 11:00".into(),
        ..ActivityRow::default()
    }])));
    sharing.set_reasons(ModelRc::new(VecModel::from(vec![ReasonRow {
        kind: "owner".into(),
        ..ReasonRow::default()
    }])));
    sharing.set_permissions(ModelRc::new(VecModel::from(vec![
        SharedString::from("view"),
        SharedString::from("edit"),
    ])));
    // It opens from the detail of an object.
    let detail = window.global::<client_ui::detail::Detail<'_>>();
    detail.set_kind("task".into());
    detail.set_heading("Kitap oku".into());
    window
        .global::<client_ui::shell::Navigation<'_>>()
        .set_detail("0198f0a0-0000-7000-8000-0000000000a1".into());
    // The panel is drawn before its people are opened.
    let _ = window.window().take_snapshot();
    ui::advance(std::time::Duration::from_secs(1));
    sharing.set_open(true);
    ui::assert_screenshots(&window, env!("CARGO_MANIFEST_DIR"), "sharing");
}

/// `UX3`: the detail of an object, a panel from the right on a wide screen and the whole screen on a
/// narrow one, with what every object has (T8.4.7).
#[test]
fn the_detail_looks_as_agreed() {
    use client_ui::detail::Detail;
    use client_ui::shell::Navigation;
    use slint::ComponentHandle;

    ui::start();
    let window = client_app::window(Locale::default()).unwrap();
    let detail = window.global::<Detail<'_>>();
    detail.set_kind("task".into());
    detail.set_heading("Kitap oku".into());
    detail.set_title("Kitap oku".into());
    detail.set_description("Her gün yirmi sayfa.".into());
    detail.set_editable(true);
    detail.set_dirty(true);
    window
        .global::<Navigation<'_>>()
        .set_detail("0198f0a0-0000-7000-8000-0000000000a1".into());
    ui::assert_screenshots(&window, env!("CARGO_MANIFEST_DIR"), "detail");
}

/// `E3`–`E6`: the strip over the edge of the top bar on a wide screen and under the top row on a
/// narrow one, with a tag selected; the Tags screen behind it (T8.4.8).
#[test]
fn tags_look_as_agreed() {
    use client_ui::shell::Navigation;
    use client_ui::tags::{TagRow, Tags};
    use slint::{Color, ComponentHandle, ModelRc, VecModel};

    ui::start();
    let window = client_app::window(Locale::default()).unwrap();
    let row = |id: &str, name: &str, team: bool, code: &str, color: Color, selected: bool| TagRow {
        id: id.into(),
        name: name.into(),
        team,
        team_name: if team { "Ev halkı".into() } else { "".into() },
        color,
        code: code.into(),
        selected,
        own: !team,
        first: id == "1",
        last: id == "4",
    };
    let rows = vec![
        row(
            "1",
            "okuma",
            false,
            "#3b82f6",
            Color::from_rgb_u8(0x3b, 0x82, 0xf6),
            true,
        ),
        row(
            "2",
            "spor",
            false,
            "",
            Color::from_argb_u8(0, 0, 0, 0),
            false,
        ),
        row(
            "3",
            "ev",
            true,
            "#16a34a",
            Color::from_rgb_u8(0x16, 0xa3, 0x4a),
            false,
        ),
        row(
            "4",
            "iş",
            false,
            "#ef4444",
            Color::from_rgb_u8(0xef, 0x44, 0x44),
            false,
        ),
    ];
    let tags = window.global::<Tags<'_>>();
    tags.set_rows(ModelRc::new(VecModel::from(rows)));
    tags.set_filtering(true);
    window.global::<Navigation<'_>>().set_screen("tags".into());
    ui::assert_screenshots(&window, env!("CARGO_MANIFEST_DIR"), "tags");
}

/// `AR1`: the palette with a result and the commands, a window on a wide screen and the whole
/// screen on a narrow one (T8.4.9).
#[test]
fn search_looks_as_agreed() {
    use client_ui::search::{CommandRow, FoundRow, Search, SearchState, TagChoice};
    use slint::{Color, ComponentHandle, ModelRc, VecModel};

    ui::start();
    let window = client_app::window(Locale::default()).unwrap();
    let search = window.global::<Search<'_>>();
    search.set_chosen_tags(ModelRc::new(VecModel::from(vec![TagChoice {
        name: "okuma".into(),
        team: false,
        team_name: "".into(),
        color: Color::from_rgb_u8(0x3b, 0x82, 0xf6),
    }])));
    search.set_tags(ModelRc::new(VecModel::from(vec![TagChoice {
        name: "okul".into(),
        team: true,
        team_name: "Ev halkı".into(),
        color: Color::from_rgb_u8(0x16, 0xa3, 0x4a),
    }])));
    search.set_found(ModelRc::new(VecModel::from(vec![FoundRow {
        title: "Kitap oku".into(),
        kind: "task".into(),
        detail: "Etiket: okuma".into(),
    }])));
    search.set_commands(ModelRc::new(VecModel::from(vec![
        CommandRow {
            label: "Çalışma oturumu başlat".into(),
            keys: "O".into(),
            icon: "session".into(),
        },
        CommandRow {
            label: "Akşam temasına geç".into(),
            keys: "⇧T".into(),
            icon: "theme".into(),
        },
    ])));
    search.set_state(SearchState::Done);
    search.set_keys("⌘K".into());
    search.set_open(true);
    ui::assert_screenshots(&window, env!("CARGO_MANIFEST_DIR"), "search");
}

/// `G6`, `G7`: the board with its columns, a late card, a finished one and an empty column, on a
/// wide and a narrow screen (T8.5.1).
#[test]
fn the_board_looks_as_agreed() {
    use client_ui::shell::Navigation;
    use client_ui::tasks::{Board, BoardCardRow, BoardColumnRow};
    use slint::{Color, ComponentHandle, ModelRc, VecModel};

    ui::start();
    let window = client_app::window(Locale::default()).unwrap();
    let card = |id: &str, title: &str, steps: (i32, i32), due: &str, late: bool| BoardCardRow {
        id: id.into(),
        title: title.into(),
        progress: if steps.0 == steps.1 {
            format!("{}/{} · tamam", steps.0, steps.1).into()
        } else {
            format!("{}/{} alt adım", steps.0, steps.1).into()
        },
        share: steps.0 as f32 / steps.1 as f32,
        done: steps.0 == steps.1,
        late,
        due: due.into(),
        dated: due != "Tarih yok",
    };
    let column =
        |id: &str, name: &str, inbox: bool, code: &str, cards: Vec<BoardCardRow>| BoardColumnRow {
            id: id.into(),
            name: name.into(),
            inbox,
            code: code.into(),
            tint: if code.is_empty() {
                Color::from_argb_u8(0, 0, 0, 0)
            } else {
                Color::from_rgb_u8(0x3b, 0x82, 0xf6)
            },
            cards: ModelRc::new(VecModel::from(cards)),
        };
    let columns = vec![
        column(
            "1",
            "Gelen kutusu",
            true,
            "",
            vec![
                card("a", "Raporu bitir", (1, 3), "3 gün geçti", true),
                card("b", "Faturaları öde", (0, 1), "Tarih yok", false),
            ],
        ),
        column(
            "2",
            "Yapılıyor",
            false,
            "#3b82f6",
            vec![card("c", "Sabah koşusu", (2, 2), "Bugün", false)],
        ),
        column("3", "Sonra", false, "", vec![]),
    ];
    let board = window.global::<Board<'_>>();
    board.set_columns(ModelRc::new(VecModel::from(columns)));
    board.set_summary("3 görev · 1 tanesi geride kaldı".into());
    board.set_late(1);
    window.global::<Navigation<'_>>().set_screen("tasks".into());
    ui::assert_screenshots(&window, env!("CARGO_MANIFEST_DIR"), "board");
}

/// `G2`, `UX11`: the new task window on its steps, in the order they are written (T8.5.2).
#[test]
fn the_new_task_window_looks_as_agreed() {
    use client_ui::shell::Navigation;
    use client_ui::tasks::NewTask;
    use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

    ui::start();
    let window = client_app::window(Locale::default()).unwrap();
    window.global::<Navigation<'_>>().set_screen("tasks".into());
    // The screen is drawn before the window opens over it.
    let _ = window.window().take_snapshot();
    ui::advance(std::time::Duration::from_secs(1));
    let new_task = window.global::<NewTask<'_>>();
    new_task.set_open(true);
    new_task.set_step(1);
    new_task.set_title("Sunumu hazırla".into());
    let steps: Vec<SharedString> = vec!["Slaytları yaz".into(), "Prova yap".into(), "".into()];
    new_task.set_steps(ModelRc::new(VecModel::from(steps)));
    ui::assert_screenshots(&window, env!("CARGO_MANIFEST_DIR"), "new-task");
}

/// `G1`–`G4`: a task's dates and steps in its detail, one given to someone (T8.5.2).
#[test]
fn a_task_detail_looks_as_agreed() {
    use client_ui::detail::Detail;
    use client_ui::shell::Navigation;
    use client_ui::shell::values::Day;
    use client_ui::tasks::{TaskDetail, TaskStepRow};
    use slint::{ComponentHandle, ModelRc, VecModel};

    ui::start();
    let window = client_app::window(Locale::default()).unwrap();
    let detail = window.global::<Detail<'_>>();
    detail.set_kind("task".into());
    detail.set_heading("Sunumu hazırla".into());
    detail.set_title("Sunumu hazırla".into());
    detail.set_editable(true);
    let part = window.global::<TaskDetail<'_>>();
    part.set_shown(true);
    part.set_editable(true);
    part.set_start(Day {
        year: 2026,
        month: 12,
        day: 15,
    });
    part.set_due(Day {
        year: 2026,
        month: 12,
        day: 20,
    });
    part.set_progress("1/3 alt adım".into());
    let row = |title: &str, done: bool, assignees: &str| TaskStepRow {
        title: title.into(),
        done,
        assignees: assignees.into(),
    };
    part.set_steps(ModelRc::new(VecModel::from(vec![
        row("Slaytları yaz", true, ""),
        row("Prova yap", false, "zeynep"),
        row("Gönder", false, ""),
    ])));
    window
        .global::<Navigation<'_>>()
        .set_detail("0198f0a0-0000-7000-8000-0000000000a1".into());
    ui::assert_screenshots(&window, env!("CARGO_MANIFEST_DIR"), "task-detail");
}
