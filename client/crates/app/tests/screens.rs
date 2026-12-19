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
/// narrow one, with what every object has (T8.4.7) and its process page (T8.6.10).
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
    // `S3`: the process page's last line and the way to it.
    detail.set_has_process(true);
    detail.set_process_known(true);
    detail.set_process_exists(true);
    detail.set_process_line("Barre'da kaldım · 3 gün önce".into());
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
        // `S3`: the first card's process page has a line.
        line: if id == "a" {
            "Taslak hazır, kaynakça kaldı · dün".into()
        } else {
            "".into()
        },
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
    board.set_lined(true);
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

/// A strip day for the screenshots: (state, share, name, today).
#[cfg(test)]
fn strip_days(
    days: &[(client_ui::routines::StripState, f32, &str)],
) -> slint::ModelRc<client_ui::routines::StripDay> {
    use client_ui::routines::StripDay;
    let last = days.len().saturating_sub(1);
    let days: Vec<StripDay> = days
        .iter()
        .enumerate()
        .map(|(index, (state, share, name))| StripDay {
            state: *state,
            share: *share,
            name: (*name).into(),
            label: (*name).into(),
            today: index == last,
        })
        .collect();
    slint::ModelRc::new(slint::VecModel::from(days))
}

/// `R4`, `R5`, `R9`, `R15`: the Rutinler screen with a partial day, a finished one and a shared
/// routine (T8.5.3).
#[test]
fn the_routines_screen_looks_as_agreed() {
    use client_ui::routines::{RoutineCardRow, Routines, StripState as S};
    use client_ui::shell::Navigation;
    use slint::{ComponentHandle, ModelRc, VecModel};

    ui::start();
    let window = client_app::window(Locale::default()).unwrap();
    let week = |today: (S, f32)| {
        strip_days(&[
            (S::Full, 1.0, "Cum"),
            (S::Partial, 0.34, "Cmt"),
            (S::Missed, 0.0, "Paz"),
            (S::Off, 0.0, "Pzt"),
            (S::Full, 1.0, "Sal"),
            (S::Partial, 0.67, "Çar"),
            (today.0, today.1, "Bugün"),
        ])
    };
    let row =
        |index: i32, title: &str, plan: &str, mode: &str, done: i32, target: i32| RoutineCardRow {
            index,
            id: index.to_string().into(),
            title: title.into(),
            plan: plan.into(),
            mode: mode.into(),
            known: true,
            scheduled: target > 0,
            done,
            target,
            complete: target > 0 && done >= target,
            live: true,
            busy: false,
            celebrate: target > 0 && done >= target,
            failed: false,
            strip: week(if target == 0 {
                (S::Off, 0.0)
            } else if done >= target {
                (S::Full, 1.0)
            } else {
                (S::Partial, done as f32 / target as f32)
            }),
            streak: "Seri: 4 tekrar".into(),
            pending: target > 0 && done < target,
            line: if index == 0 {
                "Barre'da kaldım · 3 gün önce".into()
            } else {
                "".into()
            },
        };
    let rows = vec![
        row(0, "Su iç", "Her gün · günde 8 kez", "", 5, 8),
        row(1, "Sabah esnemesi", "Her gün", "", 1, 1),
        row(
            2,
            "Kitap oku",
            "Her hafta: Pzt, Per · günde 2 kez",
            "Herkes 2'şer kez",
            0,
            0,
        ),
    ];
    let (left, right): (Vec<_>, Vec<_>) = rows.iter().cloned().partition(|row| row.index % 2 == 0);
    let model = window.global::<Routines<'_>>();
    model.set_rows(ModelRc::new(VecModel::from(rows)));
    model.set_left(ModelRc::new(VecModel::from(left)));
    model.set_right(ModelRc::new(VecModel::from(right)));
    model.set_summary("3 rutin · bugün 1 / 2 tamam".into());
    window
        .global::<Navigation<'_>>()
        .set_screen("routines".into());
    ui::assert_screenshots(&window, env!("CARGO_MANIFEST_DIR"), "routines");
}

/// `R5`, `R5a`, `R6`, `R7`, `R8`, `R9`, `R14`: a shared routine's detail with a day three days back
/// picked (T8.5.3), its turns, a turn picked for a swap and its linked tracker (T8.5.4).
#[test]
fn a_routine_detail_looks_as_agreed() {
    use client_core::charts::{self, Grid};
    use client_ui::detail::Detail;
    use client_ui::routines::{ChartMark, HeatCell, HeatLevel, PeopleDayRow, RoutineDetail};
    use client_ui::shell::Navigation;
    use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

    ui::start();
    let window = client_app::window(Locale::default()).unwrap();
    let detail = window.global::<Detail<'_>>();
    detail.set_kind("routine".into());
    detail.set_heading("Su iç".into());
    detail.set_title("Su iç".into());
    detail.set_editable(true);
    let today = chrono::NaiveDate::from_ymd_opt(2026, 12, 17).unwrap();
    let grid = Grid::ending(today, 15);
    let cells: Vec<HeatCell> = (0..grid.days)
        .map(|index| {
            let done = (index * 7 + 3) % 9;
            let level = match charts::heat_level(index % 7 != 3, done.min(8), 8) {
                charts::HeatLevel::Off => HeatLevel::Off,
                charts::HeatLevel::None => HeatLevel::None,
                charts::HeatLevel::Low => HeatLevel::Low,
                charts::HeatLevel::Middle => HeatLevel::Middle,
                charts::HeatLevel::High => HeatLevel::High,
                charts::HeatLevel::Full => HeatLevel::Full,
            };
            HeatCell {
                level,
                label: SharedString::new(),
            }
        })
        .collect();
    let part = window.global::<RoutineDetail<'_>>();
    part.set_shown(true);
    part.set_cells(ModelRc::new(VecModel::from(cells)));
    part.set_months(ModelRc::new(VecModel::from(vec![
        ChartMark {
            at: 4,
            text: "Eki".into(),
        },
        ChartMark {
            at: 8,
            text: "Kas".into(),
        },
        ChartMark {
            at: 12,
            text: "Ara".into(),
        },
    ])));
    let weekdays: Vec<SharedString> = ["Pzt", "", "Çar", "", "Cum", "", "Paz"]
        .into_iter()
        .map(SharedString::from)
        .collect();
    part.set_weekdays(ModelRc::new(VecModel::from(weekdays)));
    part.set_selected(i32::try_from(grid.days).unwrap() - 3);
    part.set_day("Pzt 15.12.2026".into());
    part.set_day_known(true);
    part.set_scheduled(true);
    part.set_done(5);
    part.set_target(8);
    part.set_markable(true);
    part.set_streak("Seri: 4 tekrar".into());
    part.set_pending(true);
    part.set_plan("Her gün".into());
    part.set_per_day("Günde 8 kez".into());
    part.set_dates("Pzt 01.12.2026 başlangıç".into());
    part.set_zone("Saat dilimi: Europe/Istanbul".into());
    part.set_reminders("09:00, 15:00".into());
    part.set_shared(true);
    part.set_mode("Toplam 8 kez (kim yaparsa)".into());
    part.set_people(ModelRc::new(VecModel::from(vec![
        PeopleDayRow {
            day: "Bugün".into(),
            lines: "Sen: 3 · zeynep: 2".into(),
        },
        PeopleDayRow {
            day: "Sal 16.12.2026".into(),
            lines: "Sen: 4 · zeynep: 4".into(),
        },
    ])));
    part.set_manage(true);
    let texts = |texts: &[&str]| -> ModelRc<SharedString> {
        ModelRc::new(VecModel::from(
            texts
                .iter()
                .map(|text| SharedString::from(*text))
                .collect::<Vec<_>>(),
        ))
    };
    part.set_next(texts(&["Bugün", "Cum 18.12.2026", "Cmt 19.12.2026"]));
    part.set_manage_shared(true);
    part.set_turns(true);
    part.set_modes(choices(&[
        ("Toplam 8 kez (kim yaparsa)", false),
        ("Herkes 8'er kez", false),
        ("Sırayla", true),
    ]));
    part.set_rotations(choices(&[("Her tekrarda", true), ("Haftalık", false)]));
    part.set_mode_applies(
        "Seçim bugünden geçerli olur; geçmiş günler kendi ayarıyla sayılır.".into(),
    );
    part.set_order(texts(&["Sen", "zeynep"]));
    part.set_upcoming(choices(&[
        ("Bugün · Sen", true),
        ("Cum 18.12.2026 · zeynep", false),
        ("Cmt 19.12.2026 · Sen", false),
    ]));
    part.set_picked_turns(1);
    part.set_linked(texts(&["Su (ml)"]));
    part.set_link_owner(true);
    window
        .global::<Navigation<'_>>()
        .set_detail("0198f0a0-0000-7000-8000-0000000000e1".into());
    ui::assert_screenshots(&window, env!("CARGO_MANIFEST_DIR"), "routine-detail");
}

fn choices(items: &[(&str, bool)]) -> slint::ModelRc<client_ui::routines::Choice> {
    let items: Vec<client_ui::routines::Choice> = items
        .iter()
        .map(|(text, chosen)| client_ui::routines::Choice {
            text: (*text).into(),
            detail: (*text).into(),
            picture: slint::Image::default(),
            chosen: *chosen,
        })
        .collect();
    slint::ModelRc::new(slint::VecModel::from(items))
}

/// `R1`, `R2`, `UX11`: the new routine window on its plan step: every week on two days, with what
/// it says and its next days (T8.5.4).
#[test]
fn the_new_routine_window_looks_as_agreed() {
    use client_ui::routines::RoutineForm;
    use client_ui::shell::Navigation;
    use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

    ui::start();
    let window = client_app::window(Locale::default()).unwrap();
    window
        .global::<Navigation<'_>>()
        .set_screen("routines".into());
    let _ = window.window().take_snapshot();
    ui::advance(std::time::Duration::from_secs(1));
    let form = window.global::<RoutineForm<'_>>();
    form.set_open(true);
    form.set_step(1);
    form.set_title("Kitap oku".into());
    form.set_frequency(1);
    form.set_interval("1".into());
    form.set_interval_label("Kaç haftada bir".into());
    let days = ["Pzt", "Sal", "Çar", "Per", "Cum", "Cmt", "Paz"];
    form.set_weekdays(choices(
        &days
            .iter()
            .enumerate()
            .map(|(index, day)| (*day, index == 0 || index == 3))
            .collect::<Vec<_>>(),
    ));
    form.set_start(client_ui::routines::Day {
        year: 2026,
        month: 12,
        day: 17,
    });
    form.set_plan("Her hafta: Pzt, Per".into());
    let next: Vec<SharedString> = ["Bugün", "Pzt 21.12.2026", "Per 24.12.2026"]
        .into_iter()
        .map(SharedString::from)
        .collect();
    form.set_next(ModelRc::new(VecModel::from(next)));
    ui::assert_screenshots(&window, env!("CARGO_MANIFEST_DIR"), "new-routine");
}

const MONTH_DAYS: [&str; 31] = [
    "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14", "15", "16", "17",
    "18", "19", "20", "21", "22", "23", "24", "25", "26", "27", "28", "29", "30", "31",
];

/// `R11`, `R13`: changing a routine's plan says it counts from today (T8.5.4).
#[test]
fn the_edit_routine_window_looks_as_agreed() {
    use client_ui::detail::Detail;
    use client_ui::routines::RoutineForm;
    use client_ui::shell::Navigation;
    use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

    ui::start();
    let window = client_app::window(Locale::default()).unwrap();
    let detail = window.global::<Detail<'_>>();
    detail.set_kind("routine".into());
    detail.set_heading("Su iç".into());
    detail.set_title("Su iç".into());
    // The window is part of the routine's detail.
    window
        .global::<client_ui::routines::RoutineDetail<'_>>()
        .set_shown(true);
    window
        .global::<Navigation<'_>>()
        .set_detail("0198f0a0-0000-7000-8000-0000000000e1".into());
    let _ = window.window().take_snapshot();
    ui::advance(std::time::Duration::from_secs(1));
    let form = window.global::<RoutineForm<'_>>();
    form.set_editing(true);
    form.set_applies(
        "Değişiklikler bugünden geçerli olur; geçmiş günler eski planla kalır.".into(),
    );
    form.set_frequency(2);
    form.set_interval("1".into());
    form.set_interval_label("Kaç ayda bir".into());
    form.set_month_days(choices(
        &(1..=32)
            .map(|day| {
                (
                    if day == 32 {
                        "Son gün"
                    } else {
                        MONTH_DAYS[day - 1]
                    },
                    day == 1 || day == 32,
                )
            })
            .collect::<Vec<_>>(),
    ));
    form.set_plan("Her ay: 1, Son gün".into());
    form.set_target("3".into());
    let reminders: Vec<SharedString> = vec!["09:00".into(), "21:30".into()];
    form.set_reminders(ModelRc::new(VecModel::from(reminders)));
    form.set_zone("Europe/Istanbul".into());
    form.set_end_error("Bitiş bugünden önce olamaz.".into());
    ui::assert_screenshots(&window, env!("CARGO_MANIFEST_DIR"), "edit-routine");
}

/// `D3`, `D4`, `D11`: the Hedefler screen with a goal behind its plan, one ahead of it and one
/// with nothing linked yet (T8.5.5).
#[test]
fn the_goals_screen_looks_as_agreed() {
    use client_ui::goals::{GoalCardRow, GoalPace, GoalTab, Goals};
    use client_ui::shell::Navigation;
    use slint::{ComponentHandle, ModelRc, VecModel};

    ui::start();
    let window = client_app::window(Locale::default()).unwrap();
    let row = |index: i32,
               title: &str,
               actual: f32,
               pace: GoalPace,
               pace_text: &str,
               links: (i32, i32, i32)| {
        GoalCardRow {
            index,
            id: index.to_string().into(),
            title: title.into(),
            known: true,
            dates: "01.12.2026 – 31.12.2026".into(),
            left: "14 gün kaldı".into(),
            measured: true,
            unmeasured: false,
            actual,
            actual_text: format!("Gerçekleşen: %{}", (actual * 100.0).round()).into(),
            pace_text: pace_text.into(),
            pace,
            ring_text: format!("%{}", (actual * 100.0).round()).into(),
            tasks: links.0,
            routines: links.1,
            other: links.2,
            unlinked: links == (0, 0, 0),
            line: if index == 0 {
                "Dördüncü kitaba başladım · bugün".into()
            } else {
                "".into()
            },
        }
    };
    let rows = vec![
        row(
            0,
            "Kitap okumak",
            0.3,
            GoalPace::Behind,
            "Tempo: plana göre %60",
            (3, 2, 1),
        ),
        row(
            1,
            "Maraton hazırlığı",
            0.55,
            GoalPace::Ahead,
            "Tempo: plana göre %110",
            (1, 2, 0),
        ),
        row(
            2,
            "Yeni dil",
            0.0,
            GoalPace::OnTrack,
            "Tempo: plana göre %0",
            (0, 0, 0),
        ),
    ];
    let model = window.global::<Goals<'_>>();
    model.set_rows(ModelRc::new(VecModel::from(rows)));
    model.set_tabs(ModelRc::new(VecModel::from(vec![
        GoalTab {
            name: "Süren".into(),
            count: 3,
        },
        GoalTab {
            name: "Tamamlanan".into(),
            count: 1,
        },
        GoalTab {
            name: "Süresi dolan".into(),
            count: 0,
        },
    ])));
    model.set_any(true);
    window.global::<Navigation<'_>>().set_screen("goals".into());
    ui::assert_screenshots(&window, env!("CARGO_MANIFEST_DIR"), "goals");
}

/// `D4`, `D6`, `D7`, `D11`: a goal's detail with its dates and pencil, both indicators and every
/// linked object's part, a page among them (T8.5.5).
#[test]
fn a_goal_detail_looks_as_agreed() {
    use client_ui::detail::Detail;
    use client_ui::goals::{GoalDetail, GoalPace, GoalShareRow};
    use client_ui::shell::Navigation;
    use slint::{ComponentHandle, ModelRc, VecModel};

    ui::start();
    let window = client_app::window(Locale::default()).unwrap();
    let detail = window.global::<Detail<'_>>();
    detail.set_kind("goal".into());
    detail.set_heading("Kitap okumak".into());
    detail.set_title("Kitap okumak".into());
    detail.set_editable(true);
    let part = window.global::<GoalDetail<'_>>();
    part.set_shown(true);
    part.set_editable(true);
    part.set_dates("01.12.2026 – 31.12.2026".into());
    part.set_left("14 gün kaldı".into());
    part.set_measured(true);
    part.set_actual(0.3);
    part.set_expected(0.5);
    part.set_actual_value("%30".into());
    part.set_actual_text("Gerçekleşen: %30".into());
    part.set_pace_text("Tempo: plana göre %60".into());
    part.set_pace(GoalPace::Behind);
    part.set_pace_hint("Plandan geridesin · Bugüne kadar beklenen: %50".into());
    part.set_shares(ModelRc::new(VecModel::from(vec![
        GoalShareRow {
            kind: "Görev".into(),
            title: "Okuma listesi yap".into(),
            actual: 0.25,
            expected: 0.5,
            actual_line: "Gerçekleşen %25 · beklenen %50".into(),
            figures: "1 / 4 · beklenen 2".into(),
            contribution: "Hedefe katkısı: %13 (payı %50)".into(),
            ..GoalShareRow::default()
        },
        GoalShareRow {
            kind: "Rutin".into(),
            title: "Her gün 20 sayfa".into(),
            not_started: true,
            ..GoalShareRow::default()
        },
        GoalShareRow {
            kind: "Sayfa".into(),
            title: "Okuma notları".into(),
            page: true,
            ..GoalShareRow::default()
        },
    ])));
    set_goal_links(&part);
    window
        .global::<Navigation<'_>>()
        .set_detail("0198f0a0-0000-7000-8000-0000000000a1".into());
    ui::assert_screenshots(&window, env!("CARGO_MANIFEST_DIR"), "goal-detail");
}

/// `D2`, `D3`, `D10`: the linked objects with their shares; someone waits for one's owner.
fn set_goal_links(part: &client_ui::goals::GoalDetail<'_>) {
    use client_ui::goals::{GoalLinkRow, GoalWaiter};
    use slint::{ModelRc, VecModel};

    let row = |kind: &str, title: &str, share: &str, waiting: Vec<GoalWaiter>| GoalLinkRow {
        kind: kind.into(),
        title: title.into(),
        share: share.into(),
        page: share.is_empty(),
        waiting: ModelRc::new(VecModel::from(waiting)),
    };
    part.set_links(ModelRc::new(VecModel::from(vec![
        row(
            "Görev",
            "Okuma listesi yap",
            "Payı: %50",
            vec![GoalWaiter {
                initial: "M".into(),
                text:
                    "Mert, \"Okuma listesi yap\" nesnesini göremiyor; sahibinin onayını bekliyor."
                        .into(),
            }],
        ),
        row("Rutin", "Her gün 20 sayfa", "Payı: %50", Vec::new()),
        row("Sayfa", "Okuma notları", "", Vec::new()),
    ])));
}

/// `D8`: the picker, with the reason one object cannot be linked under it (T8.5.6).
#[test]
fn the_goal_link_picker_looks_as_agreed() {
    use client_ui::detail::Detail;
    use client_ui::goals::{GoalCandidateRow, GoalDetail};
    use client_ui::shell::Navigation;
    use slint::{ComponentHandle, ModelRc, VecModel};

    ui::start();
    let window = client_app::window(Locale::default()).unwrap();
    let detail = window.global::<Detail<'_>>();
    detail.set_kind("goal".into());
    detail.set_heading("Kitap okumak".into());
    detail.set_title("Kitap okumak".into());
    detail.set_editable(true);
    let part = window.global::<GoalDetail<'_>>();
    part.set_shown(true);
    part.set_editable(true);
    part.set_dates("01.12.2026 – 31.12.2026".into());
    part.set_measured(true);
    set_goal_links(&part);
    window
        .global::<Navigation<'_>>()
        .set_detail("0198f0a0-0000-7000-8000-0000000000a1".into());
    let _ = window.window().take_snapshot();
    ui::advance(std::time::Duration::from_secs(1));
    part.set_candidates(ModelRc::new(VecModel::from(vec![
        GoalCandidateRow {
            kind: "Görev".into(),
            title: "Kitap seç".into(),
            refusal: "Nesnenin üyeleri hedefin üyeleriyle aynı olmalı. Yalnız kendi, kimseyle \
                      paylaşılmamış nesneni üyeler olmadan bağlayabilirsin."
                .into(),
            ..GoalCandidateRow::default()
        },
        GoalCandidateRow {
            kind: "Takip".into(),
            title: "Okunan sayfa".into(),
            checking: true,
            ..GoalCandidateRow::default()
        },
        GoalCandidateRow {
            kind: "Sayfa".into(),
            title: "Kitap listesi".into(),
            ..GoalCandidateRow::default()
        },
    ])));
    part.set_picker_open(true);
    ui::assert_screenshots(&window, env!("CARGO_MANIFEST_DIR"), "goal-link-picker");
}

/// `D1`, `D8`, `UX11`: the new goal window on a pick step (T8.5.6).
#[test]
fn the_new_goal_window_looks_as_agreed() {
    use client_ui::goals::{Choice, NewGoal};
    use client_ui::shell::Navigation;
    use slint::{ComponentHandle, ModelRc, VecModel};

    ui::start();
    let window = client_app::window(Locale::default()).unwrap();
    window.global::<Navigation<'_>>().set_screen("goals".into());
    let _ = window.window().take_snapshot();
    ui::advance(std::time::Duration::from_secs(1));
    let new_goal = window.global::<NewGoal<'_>>();
    new_goal.set_open(true);
    new_goal.set_step(2);
    new_goal.set_title("Kitap okumak".into());
    new_goal.set_search_label("Görev ara".into());
    let pick = |text: &str, chosen: bool| Choice {
        text: text.into(),
        chosen,
        ..Choice::default()
    };
    new_goal.set_picks(ModelRc::new(VecModel::from(vec![
        pick("Okuma listesi yap", true),
        pick("Kütüphaneye üye ol", false),
        pick("Kitap seç", true),
    ])));
    ui::assert_screenshots(&window, env!("CARGO_MANIFEST_DIR"), "new-goal");
}

/// `K1`, `K2`: the Takipler screen, a budget past its limit and a book on its way (T8.5.7).
#[test]
fn the_trackers_screen_looks_as_agreed() {
    use client_ui::shell::Navigation;
    use client_ui::trackers::{TrackerCardRow, Trackers};
    use slint::{ComponentHandle, ModelRc, VecModel};

    ui::start();
    let window = client_app::window(Locale::default()).unwrap();
    let trackers = window.global::<Trackers<'_>>();
    trackers.set_any(true);
    trackers.set_rows(ModelRc::new(VecModel::from(vec![
        TrackerCardRow {
            index: 0,
            title: "Aylık bütçe".into(),
            preset: 1,
            sentence: "Her ay en fazla 1000 TL".into(),
            measured: true,
            status: "1050,25 TL / 1000 TL kullanıldı".into(),
            share: 1.0,
            over: true,
            note: "Sınır 50,25 TL aşıldı".into(),
            ..TrackerCardRow::default()
        },
        TrackerCardRow {
            index: 1,
            title: "Kitap okuma".into(),
            preset: 0,
            sentence: "Her hafta en az 20 sayfa".into(),
            line: "Barre'da kaldım · 3 gün önce".into(),
            measured: true,
            status: "12,5 sayfa / 20 sayfa".into(),
            share: 0.625,
            ..TrackerCardRow::default()
        },
        TrackerCardRow {
            index: 2,
            title: "Spor".into(),
            preset: 2,
            sentence: "Her hafta en az 3 kez".into(),
            ..TrackerCardRow::default()
        },
    ])));
    window
        .global::<Navigation<'_>>()
        .set_screen("trackers".into());
    ui::assert_screenshots(&window, env!("CARGO_MANIFEST_DIR"), "trackers");
}

/// `K5`: with no tracker yet, the presets invite the first one.
#[test]
fn the_tracker_presets_look_as_agreed() {
    use client_ui::shell::Navigation;
    use client_ui::trackers::{TrackerPreset, Trackers};
    use slint::{ComponentHandle, ModelRc, VecModel};

    ui::start();
    let window = client_app::window(Locale::default()).unwrap();
    let preset = |name: &str, hint: &str| TrackerPreset {
        name: name.into(),
        hint: hint.into(),
    };
    window
        .global::<Trackers<'_>>()
        .set_presets(ModelRc::new(VecModel::from(vec![
            preset(
                "Biriktir",
                "Kayıtlar toplanır: okunan sayfa, çalışılan dakika, atılan adım.",
            ),
            preset(
                "Sınırda kal",
                "Kayıtlar toplanır ve bir sınırın altında kalırsın: bütçe, kalori.",
            ),
            preset(
                "Kaç kez yaptım",
                "Her kayıt bir kez sayılır: spora gittiğin günler, içtiğin bardaklar.",
            ),
            preset(
                "Son değeri izle",
                "En son yazdığın değer önemlidir: kilo, bakiye.",
            ),
            preset(
                "En iyi değerim",
                "Dönemdeki en yüksek değerin önemlidir: koşu mesafesi, kaldırılan ağırlık.",
            ),
        ])));
    window
        .global::<Navigation<'_>>()
        .set_screen("trackers".into());
    ui::assert_screenshots(&window, env!("CARGO_MANIFEST_DIR"), "tracker-presets");
}

/// `K5`: the new tracker form, read like a sentence.
#[test]
fn the_new_tracker_window_looks_as_agreed() {
    use client_ui::shell::Navigation;
    use client_ui::trackers::{Choice, NewTracker};
    use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

    ui::start();
    let window = client_app::window(Locale::default()).unwrap();
    window
        .global::<Navigation<'_>>()
        .set_screen("trackers".into());
    let _ = window.window().take_snapshot();
    ui::advance(std::time::Duration::from_secs(1));
    let form = window.global::<NewTracker<'_>>();
    form.set_open(true);
    let names: Vec<SharedString> = [
        "Biriktir",
        "Sınırda kal",
        "Kaç kez yaptım",
        "Son değeri izle",
        "En iyi değerim",
    ]
    .into_iter()
    .map(SharedString::from)
    .collect();
    form.set_presets(ModelRc::new(VecModel::from(names)));
    form.set_preset(2);
    form.set_preset_hint(
        "Her kayıt bir kez sayılır: spora gittiğin günler, içtiğin bardaklar.".into(),
    );
    let choice = |text: &str| Choice {
        text: text.into(),
        ..Choice::default()
    };
    form.set_periods(ModelRc::new(VecModel::from(vec![
        choice("Her gün"),
        choice("Her hafta"),
        choice("Her ay"),
        choice("Toplamda"),
        choice("Belirli tarihler arasında"),
    ])));
    form.set_period(1);
    form.set_title("Spor".into());
    form.set_target("3".into());
    form.set_unit("kez".into());
    form.set_compare("en az".into());
    form.set_sentence("Her hafta en az 3 kez".into());
    ui::assert_screenshots(&window, env!("CARGO_MANIFEST_DIR"), "new-tracker");
}

/// `K2`–`K4`: a tracker's period, a new entry, its last 14 days and its entries.
#[test]
fn a_tracker_detail_looks_as_agreed() {
    use client_ui::detail::Detail;
    use client_ui::shell::Navigation;
    use client_ui::trackers::{Bar, TrackerDetail, TrackerEntryRow};
    use slint::{ComponentHandle, ModelRc, VecModel};

    ui::start();
    let window = client_app::window(Locale::default()).unwrap();
    let detail = window.global::<Detail<'_>>();
    detail.set_kind("tracker".into());
    detail.set_heading("Aylık bütçe".into());
    detail.set_title("Aylık bütçe".into());
    detail.set_editable(true);
    let part = window.global::<TrackerDetail<'_>>();
    part.set_shown(true);
    part.set_editable(true);
    part.set_deletable(true);
    part.set_measured(true);
    part.set_period("01.12.2026 – 31.12.2026".into());
    part.set_status("750 TL / 1000 TL kullanıldı".into());
    part.set_share(0.75);
    part.set_note("Kalan: 250 TL".into());
    part.set_value_label("Değer (TL)".into());
    part.set_charted(true);
    let heights = [
        None,
        Some(0.4),
        Some(0.2),
        None,
        Some(0.9),
        Some(0.5),
        None,
        Some(0.3),
        Some(1.0),
        None,
        Some(0.6),
        Some(0.1),
        None,
        Some(0.7),
    ];
    let bars: Vec<Bar> = heights
        .iter()
        .enumerate()
        .map(|(index, share)| Bar {
            given: share.is_some(),
            share: share.unwrap_or_default(),
            name: match index {
                0 => "4".into(),
                13 => "17".into(),
                _ => "".into(),
            },
            label: "".into(),
            strong: index == 13,
        })
        .collect();
    part.set_bars(ModelRc::new(VecModel::from(bars)));
    part.set_entries(ModelRc::new(VecModel::from(vec![
        TrackerEntryRow {
            day: "17.12.2026".into(),
            note: "Market".into(),
            amount: "112,35 TL".into(),
            deletable: true,
        },
        TrackerEntryRow {
            day: "15.12.2026".into(),
            note: "".into(),
            amount: "40 TL".into(),
            deletable: false,
        },
    ])));
    window
        .global::<Navigation<'_>>()
        .set_detail("0198f0a0-0000-7000-8000-0000000000c1".into());
    ui::assert_screenshots(&window, env!("CARGO_MANIFEST_DIR"), "tracker-detail");
}

/// Rows for the calendar's pictures: December 2026 seen from Thursday the 17th.
fn calendar_days(
    count: usize,
    first: u32,
    month_view: bool,
) -> Vec<client_ui::calendar::CalendarDayRow> {
    use client_ui::calendar::{CalendarDayRow, CalendarEntryRow};
    use slint::{ModelRc, VecModel};

    let entry = |title: &str, kind: &str, label: &str, done: bool| CalendarEntryRow {
        index: 0,
        title: title.into(),
        kind: kind.into(),
        label: label.into(),
        done,
    };
    let weekdays = [
        "Pazartesi",
        "Salı",
        "Çarşamba",
        "Perşembe",
        "Cuma",
        "Cumartesi",
        "Pazar",
    ];
    (0..count)
        .map(|index| {
            // The month view starts on Monday 30 November.
            let (number, outside) = if month_view {
                match index {
                    0 => (30, true),
                    32.. => (u32::try_from(index).unwrap() - 31, true),
                    _ => (u32::try_from(index).unwrap(), false),
                }
            } else {
                (first + u32::try_from(index).unwrap(), false)
            };
            let entries = match (number, outside) {
                (15, false) => vec![entry("Rapor", "task", "Görev başlıyor", false)],
                (16 | 9 | 2 | 23, false) => vec![entry("Yürüyüş", "routine", "Rutin", false)],
                (17, false) => vec![
                    entry("Rapor", "task", "Görev bitiyor", false),
                    entry("Taşınma", "task", "Görev bitiyor", true),
                    entry("Yürüyüş", "routine", "Rutin", false),
                    entry("Kitap", "goal", "Hedef başlıyor", false),
                ],
                (24, false) => vec![entry("Bütçe planı", "goal", "Hedef bitiyor", false)],
                _ => Vec::new(),
            };
            let shown = if month_view {
                entries.len().min(3)
            } else {
                entries.len()
            };
            let more = if entries.len() > shown {
                format!("+{} daha", entries.len() - shown)
            } else {
                String::new()
            };
            CalendarDayRow {
                index: i32::try_from(index).unwrap(),
                number: number.to_string().into(),
                heading: format!("{number} Aralık {}", weekdays[index % 7]).into(),
                label: "".into(),
                today: number == 17 && !outside,
                outside,
                entries: ModelRc::new(VecModel::from(entries[..shown].to_vec())),
                more: more.into(),
            }
        })
        .collect()
}

/// `C1`: the calendar in its three views.
fn calendar_window(
    view: i32,
    title: &str,
    days: Vec<client_ui::calendar::CalendarDayRow>,
) -> client_ui::shell::AppWindow {
    use client_ui::calendar::{CalendarEntryRow, CalendarPage, TabItem};
    use client_ui::shell::Navigation;
    use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

    ui::start();
    let window = client_app::window(Locale::default()).unwrap();
    let page = window.global::<CalendarPage<'_>>();
    page.set_view(view);
    page.set_title(title.into());
    page.set_views(ModelRc::new(VecModel::from(
        ["Gün", "Hafta", "Ay"]
            .map(|text| TabItem {
                text: text.into(),
                ..TabItem::default()
            })
            .to_vec(),
    )));
    page.set_weekdays(ModelRc::new(VecModel::from(
        ["Pzt", "Sal", "Çar", "Per", "Cum", "Cmt", "Paz"]
            .map(SharedString::from)
            .to_vec(),
    )));
    page.set_days(ModelRc::new(VecModel::from(days)));
    page.set_running(ModelRc::new(VecModel::from(vec![CalendarEntryRow {
        index: 0,
        title: "Yıl hedefi".into(),
        kind: "goal".into(),
        label: "Hedef".into(),
        done: false,
    }])));
    window
        .global::<Navigation<'_>>()
        .set_screen("calendar".into());
    window
}

#[test]
fn the_calendar_month_looks_as_agreed() {
    let window = calendar_window(2, "Aralık 2026", calendar_days(35, 0, true));
    ui::assert_screenshots(&window, env!("CARGO_MANIFEST_DIR"), "calendar-month");
}

#[test]
fn the_calendar_week_looks_as_agreed() {
    let window = calendar_window(1, "14 Ara – 20 Ara 2026", calendar_days(7, 14, false));
    ui::assert_screenshots(&window, env!("CARGO_MANIFEST_DIR"), "calendar-week");
}

#[test]
fn the_calendar_day_looks_as_agreed() {
    let window = calendar_window(0, "17 Aralık 2026 Perşembe", calendar_days(1, 17, false));
    ui::assert_screenshots(&window, env!("CARGO_MANIFEST_DIR"), "calendar-day");
}

/// `W1`–`W5`: a session with a pomodoro running, its log and its totals.
fn session_window(focus: bool) -> client_ui::shell::AppWindow {
    use client_ui::sessions::{
        Bar, Choice, SessionItemRow, SessionLogRow, SessionPage, SessionPastRow, SessionPresetRow,
        TabItem,
    };
    use client_ui::shell::Navigation;
    use slint::{ComponentHandle, ModelRc, VecModel};

    ui::start();
    let window = client_app::window(Locale::default()).unwrap();
    let page = window.global::<SessionPage<'_>>();
    page.set_listing(false);
    page.set_none(false);
    page.set_state(0);
    page.set_clock("13:42".into());
    page.set_countdown(true);
    page.set_share(0.45);
    page.set_mode_name("Pomodoro".into());
    page.set_has_item(true);
    page.set_item_title("Taşınma raporu".into());
    page.set_presets(ModelRc::new(VecModel::from(
        [
            ("Pomodoro", "25 dk"),
            ("Kısa mola", "5 dk"),
            ("Uzun mola", "15 dk"),
            ("Kronometre", ""),
            ("Serbest mola", ""),
        ]
        .map(|(name, detail)| SessionPresetRow {
            name: name.into(),
            detail: detail.into(),
        })
        .to_vec(),
    )));
    page.set_log(ModelRc::new(VecModel::from(vec![
        SessionLogRow {
            title: "25 dk · Taşınma raporu".into(),
            detail: "08:30 başladı · 08:40 duraklatıldı · 08:45 devam etti · 09:00 durdu".into(),
            paused: "5 dk duraklatıldı".into(),
            current: false,
            rest: false,
        },
        SessionLogRow {
            title: "5 dk mola".into(),
            detail: "09:00 başladı · 09:05 durdu".into(),
            paused: "".into(),
            current: false,
            rest: true,
        },
        SessionLogRow {
            title: "11 dk · Taşınma raporu".into(),
            detail: "09:05 başladı".into(),
            paused: "".into(),
            current: true,
            rest: false,
        },
    ])));
    page.set_endings(ModelRc::new(VecModel::from(
        ["Sıfırda dur", "Saymaya devam et"]
            .map(|text| Choice {
                text: text.into(),
                ..Choice::default()
            })
            .to_vec(),
    )));
    page.set_work_total("2 sa 5 dk".into());
    page.set_break_total("20 dk".into());
    page.set_bars_label("Son 7 gün".into());
    page.set_bars(ModelRc::new(VecModel::from(
        [
            ("Cum", 0.4),
            ("Cmt", 0.0),
            ("Paz", 0.2),
            ("Pzt", 1.0),
            ("Sal", 0.7),
            ("Çar", 0.5),
            ("Per", 0.8),
        ]
        .iter()
        .enumerate()
        .map(|(index, (name, share))| Bar {
            given: true,
            share: *share,
            name: (*name).into(),
            label: (*name).into(),
            strong: index == 6,
        })
        .collect::<Vec<_>>(),
    )));
    page.set_scopes(ModelRc::new(VecModel::from(
        ["Bugün", "Bu hafta", "Tümü"]
            .map(|text| TabItem {
                text: text.into(),
                ..TabItem::default()
            })
            .to_vec(),
    )));
    page.set_items(ModelRc::new(VecModel::from(vec![
        SessionItemRow {
            title: "Taşınma raporu".into(),
            total: "2 sa 6 dk".into(),
            line: "3 oturum · ortalama 42 dk".into(),
        },
        SessionItemRow {
            title: "Sabah yürüyüşü".into(),
            total: "40 dk".into(),
            line: "2 oturum · ortalama 20 dk".into(),
        },
    ])));
    page.set_past(ModelRc::new(VecModel::from(vec![SessionPastRow {
        title: "17 Aralık 2026 Perşembe".into(),
        line: "50 dk çalışma · 10 dk mola · 3 dilim".into(),
        open: true,
    }])));
    page.set_focus(focus);
    window
        .global::<Navigation<'_>>()
        .set_screen("session".into());
    window
}

#[test]
fn the_session_looks_as_agreed() {
    let window = session_window(false);
    ui::assert_screenshots(&window, env!("CARGO_MANIFEST_DIR"), "session");
}

#[test]
fn focus_mode_looks_as_agreed() {
    let window = session_window(true);
    ui::assert_screenshots(&window, env!("CARGO_MANIFEST_DIR"), "session-focus");
}

/// `W10`: the open sessions, personal and shared, and an invitation.
#[test]
fn the_session_list_looks_as_agreed() {
    use client_ui::sessions::{SessionInviteRow, SessionOpenRow, SessionPage};
    use client_ui::shell::Navigation;
    use slint::{ComponentHandle, ModelRc, VecModel};

    ui::start();
    let window = client_app::window(Locale::default()).unwrap();
    let page = window.global::<SessionPage<'_>>();
    page.set_listing(true);
    page.set_has_personal(true);
    page.set_can_share(true);
    page.set_opens(ModelRc::new(VecModel::from(vec![
        SessionOpenRow {
            title: "Kişisel oturum".into(),
            line: "Pomodoro · Duraklatıldı".into(),
            label: "Kişisel oturumu aç".into(),
        },
        SessionOpenRow {
            title: "Katılımcılar: Ada, Sen".into(),
            line: "Kronometre".into(),
            label: "Ada, Sen ile oturumu aç".into(),
        },
    ])));
    page.set_invites(ModelRc::new(VecModel::from(vec![SessionInviteRow {
        text: "Can seni ortak oturuma çağırıyor.".into(),
        label: "Can kişisinin oturumuna katıl".into(),
    }])));
    page.set_work_total("2 sa 5 dk".into());
    page.set_break_total("20 dk".into());
    page.set_bars_label("Son 7 gün".into());
    window
        .global::<Navigation<'_>>()
        .set_screen("session".into());
    ui::assert_screenshots(&window, env!("CARGO_MANIFEST_DIR"), "session-list");
}

/// `H1`–`H7`: the day with routines, a late task, what comes next and an open session.
#[test]
fn today_looks_as_agreed() {
    use client_ui::shell::Navigation;
    use client_ui::today::{TodayPage, TodayRoutineRow, TodayRow};
    use slint::{ComponentHandle, ModelRc, VecModel};

    let row = |index: i32, title: &str, kind: &str, line: &str, late: bool, share: f32| TodayRow {
        index,
        title: title.into(),
        kind: kind.into(),
        line: line.into(),
        late,
        share,
    };
    let rows = |rows: Vec<TodayRow>| ModelRc::new(VecModel::from(rows));
    ui::start();
    let window = client_app::window(Locale::default()).unwrap();
    let page = window.global::<TodayPage<'_>>();
    page.set_known(true);
    page.set_date_line("17 Aralık Perşembe".into());
    page.set_greeting("Günaydın, ada".into());
    page.set_summary(
        "Bugün seni 1 rutin ve 1 geciken görev bekliyor. Küçük bir adımla başla.".into(),
    );
    page.set_progress(1.0 / 3.0);
    page.set_progress_label("Bugünün ilerlemesi: 3 işten 1 tamamlandı".into());
    page.set_progress_hint("Güzel gidiyorsun.".into());
    page.set_routines(ModelRc::new(VecModel::from(vec![
        TodayRoutineRow {
            index: 0,
            title: "Yürüyüş".into(),
            line: "1 / 1 · tamam".into(),
            done: 1,
            target: 1,
            complete: true,
            ..TodayRoutineRow::default()
        },
        TodayRoutineRow {
            index: 1,
            title: "Okuma".into(),
            line: "0 / 2 bugün".into(),
            done: 0,
            target: 2,
            ..TodayRoutineRow::default()
        },
    ])));
    page.set_routines_count("1 / 2 tamamlandı".into());
    page.set_overdue(rows(vec![row(
        0,
        "Rapor",
        "task",
        "Dün bitecekti · 1/3 alt adım",
        true,
        -1.0,
    )]));
    page.set_overdue_count("Dünden kaldı".into());
    page.set_upcoming(rows(vec![row(
        1,
        "Sunum",
        "task",
        "2 gün sonra bitecek · 0/2 alt adım",
        false,
        -1.0,
    )]));
    page.set_goals(rows(vec![row(
        2,
        "Yıl hedefi",
        "goal",
        "Gerçekleşen %40 · tempo %80",
        false,
        0.4,
    )]));
    page.set_resume(rows(vec![row(
        3,
        "Notlar",
        "task",
        "Taslak bitti",
        false,
        -1.0,
    )]));
    page.set_forgotten(rows(vec![row(4, "Su", "tracker", "Takip", false, -1.0)]));
    page.set_forgotten_heading("7 gündür dokunulmayanlar".into());
    page.set_has_session(true);
    page.set_session_line("Pomodoro · Duraklatıldı".into());
    window.global::<Navigation<'_>>().set_screen("today".into());
    ui::assert_screenshots(&window, env!("CARGO_MANIFEST_DIR"), "today");
}

/// Defterler with a page open (`Y6`, `Y9`): the notebook's menu beside the page on a wide screen;
/// on a narrow one the page alone, with a way back to the list (T8.6.9).
fn notebooks_window(reading: bool) -> client_ui::shell::AppWindow {
    use client_ui::notes::{NotebookRow, Notes, PageChip, PagePerson, PageRow};
    use client_ui::shell::Navigation;
    use slint::{ComponentHandle, ModelRc, VecModel};

    ui::start();
    let window = client_app::window(Locale::default()).unwrap();
    let notes = window.global::<Notes<'_>>();
    notes.set_notebooks(ModelRc::new(VecModel::from(vec![NotebookRow {
        title: "Ortak proje".into(),
        shared: true,
        current: true,
        ..NotebookRow::default()
    }])));
    notes.set_notebook_title("Ortak proje".into());
    notes.set_notebook_shared(true);
    let pages: Vec<PageRow> = ["Haftalık plan", "Okuma notları", "Fikirler"]
        .iter()
        .enumerate()
        .map(|(index, title)| PageRow {
            title: (*title).into(),
            current: index == 0,
        })
        .collect();
    notes.set_pages(ModelRc::new(VecModel::from(pages)));
    notes.set_page_open(true);
    notes.set_page_title("Haftalık plan".into());
    notes.set_links(ModelRc::new(VecModel::from(vec![PageChip {
        kind: "Görev".into(),
        title: "Rapor yaz".into(),
    }])));
    notes.set_people(ModelRc::new(VecModel::from(vec![
        PagePerson {
            name: "Mert".into(),
            here: true,
        },
        PagePerson {
            name: "Ayşe".into(),
            here: false,
        },
    ])));
    notes.set_can_share(true);
    notes.set_reading(reading);
    window
        .global::<Navigation<'_>>()
        .set_screen("notebooks".into());
    window
}

#[test]
fn the_notebooks_look_as_agreed() {
    let window = notebooks_window(false);
    ui::assert_screenshots(&window, env!("CARGO_MANIFEST_DIR"), "notebooks");
}

#[test]
fn a_page_of_a_notebook_looks_as_agreed() {
    let window = notebooks_window(true);
    ui::assert_screenshots(&window, env!("CARGO_MANIFEST_DIR"), "notebooks-page");
}

/// `Y8`, `V7`: who would gain and who would lose access, before a page moves.
#[test]
fn the_move_warning_looks_as_agreed() {
    use client_ui::notes::Notes;
    use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

    let window = notebooks_window(true);
    let notes = window.global::<Notes<'_>>();
    let names = |names: &[&str]| -> ModelRc<SharedString> {
        ModelRc::new(VecModel::from(
            names
                .iter()
                .map(|name| SharedString::from(*name))
                .collect::<Vec<_>>(),
        ))
    };
    notes.set_gaining(names(&["Mert"]));
    notes.set_losing(names(&["Ayşe", ""]));
    // The screen is there before the dialog is asked for, as in the app.
    let _ = window.window().take_snapshot();
    notes.set_warning(true);
    ui::assert_screenshots(&window, env!("CARGO_MANIFEST_DIR"), "notebooks-move");
}

/// `Y3`: the versions, newest first, and the text of the one chosen.
#[test]
fn the_version_history_looks_as_agreed() {
    use client_ui::notes::{Notes, VersionRow};
    use slint::{ComponentHandle, ModelRc, VecModel};

    let window = notebooks_window(true);
    let notes = window.global::<Notes<'_>>();
    notes.set_versions(ModelRc::new(VecModel::from(vec![
        VersionRow {
            when: "19.12.2026 14:05".into(),
            preview: "Pazartesi: spor, okuma".into(),
        },
        VersionRow {
            when: "18.12.2026 09:40".into(),
            preview: "Pazartesi: spor".into(),
        },
    ])));
    notes.set_version_chosen(0);
    notes.set_version_text("Pazartesi: spor, okuma\nSalı: yüzme ve kitap.".into());
    notes.set_may_restore(true);
    let _ = window.window().take_snapshot();
    notes.set_listing_versions(true);
    ui::assert_screenshots(&window, env!("CARGO_MANIFEST_DIR"), "notebooks-versions");
}
