//! Teams, roles and the permission matrix (T8.7.3, PRD `TK1`–`TK5`, `TK7`, `V12`) against a fake
//! server.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::rc::Rc;

use crate::support::{Trial, sign_in, start};
use client_core::route::{Route, Screen};
use client_ui::teams::{TeamNote, TeamsPage};
use serde_json::{Value, json};
use slint::{ComponentHandle, Model};
use uuid::Uuid;

const ADA: &str = "0198f0a0-0000-7000-8000-000000000001";
const MERT: &str = "0198f0a0-0000-7000-8000-000000000002";
const ZEYNEP: &str = "0198f0a0-0000-7000-8000-000000000003";
const HOME: &str = "0198f0a0-0000-7000-8000-0000000000a1";
const OFFICE: &str = "0198f0a0-0000-7000-8000-0000000000a2";
const TAG: &str = "0198f0a0-0000-7000-8000-0000000000b1";
const NOTEBOOK: &str = "0198f0a0-0000-7000-8000-0000000000b2";

// The window's event loop belongs to one thread for the whole run, so the cases run one after the
// other in one test, each with its own window and server.
#[test]
fn teams() {
    if !crate::support::own_process() {
        return;
    }
    tk1_teams_are_listed_made_and_left();
    tk2_an_invitation_makes_a_member_only_when_accepted();
    tk5_members_and_guests_see_no_settings();
    tk3_an_admin_edits_the_matrix_and_saves_it();
    tk3_a_manager_reads_the_matrix_and_removes_members_only();
    tk3_the_last_admin_cannot_step_down();
    tk6_the_board_shows_what_the_team_is_at();
    a2_the_log_is_narrowed_and_read_a_page_at_a_time();
    v12_team_tags_and_notebooks_are_made_here();
}

fn page(trial: &Trial) -> TeamsPage<'_> {
    trial.window.global::<TeamsPage<'_>>()
}

fn team(id: &str, name: &str, role: &str) -> Value {
    json!({ "id": id, "name": name, "color": "#16a34a", "logo_url": null,
            "created_at": "2026-12-01T08:00:00Z", "role": role })
}

fn member(id: &str, name: &str, role: &str, active: bool) -> Value {
    json!({ "user_id": id, "display_name": name, "role": role, "active": active })
}

fn rights(role: &str, item: &[&str], team: &[&str]) -> Value {
    json!({ "role": role, "item": item, "team": team })
}

fn matrix() -> Value {
    json!({ "roles": [
        rights("admin", &["view", "edit", "share", "link", "manage", "delete"],
               &["create_items", "assign", "invite_members", "manage_tags", "create_notebooks", "view_activity"]),
        rights("manager", &["view", "edit", "share", "link", "manage"],
               &["create_items", "assign", "invite_members", "manage_tags", "create_notebooks", "view_activity"]),
        rights("member", &["view", "edit"], &["create_items"]),
        rights("guest", &["view"], &[])
    ] })
}

fn on_teams(teams: Value) -> Rc<Trial> {
    on_teams_with(teams, |_| {})
}

/// Signed in with `teams`, and what `prepare` serves, on Takımlar.
fn on_teams_with(teams: Value, prepare: impl FnOnce(&Trial)) -> Rc<Trial> {
    let trial = start();
    trial.backend.set("GET /teams", teams);
    trial.backend.set("GET /notebooks", json!([]));
    prepare(&trial);
    sign_in(&trial);
    trial.navigator.open(Screen::Teams);
    trial.until(|trial| !page(trial).get_loading());
    trial
}

/// The settings of `HOME`, where the user has `role`.
fn on_settings(role: &str) -> Rc<Trial> {
    on_settings_with(role, |_| {})
}

fn on_settings_with(role: &str, prepare: impl FnOnce(&Trial)) -> Rc<Trial> {
    let trial = on_teams_with(json!([team(HOME, "Ev", role)]), prepare);
    trial.backend.set(
        &format!("GET /teams/{HOME}"),
        json!({ "team": team(HOME, "Ev", role), "members": [
            member(ADA, "ada", role, true),
            member(MERT, "mert", "member", true),
            member(ZEYNEP, "zeynep", "guest", false)
        ] }),
    );
    trial
        .backend
        .set(&format!("GET /teams/{HOME}/matrix"), matrix());
    // Tall enough that the whole page is in view: what is scrolled away is not found.
    trial
        .window
        .window()
        .set_size(slint::LogicalSize::new(900.0, 4000.0));
    if role == "admin" || role == "manager" {
        trial.press("Ev ayarları");
    } else {
        trial.navigator.show_detail(Uuid::parse_str(HOME).unwrap());
    }
    trial.until(|trial| !page(trial).get_settings_loading());
    trial
}

/// The request `GET /activity` with `filter` (JSON in the client's field order), as the client
/// writes its query.
fn activity(filter: &str, limit: u32, cursor: Option<&str>) -> String {
    let encode = |text: &str| -> String {
        text.bytes()
            .map(|byte| match byte {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'*' | b'-' | b'.' | b'_' => {
                    (byte as char).to_string()
                }
                b' ' => "+".to_owned(),
                other => format!("%{other:02X}"),
            })
            .collect()
    };
    let mut path = format!("GET /activity?filter={}&limit={limit}", encode(filter));
    if let Some(cursor) = cursor {
        path.push_str(&format!("&cursor={}", encode(cursor)));
    }
    path
}

fn event(id: u128, kind: &str, actor: Option<&str>, title: &str) -> Value {
    json!({
        "id": Uuid::from_u128(id), "actor_id": actor, "item_id": Uuid::from_u128(id + 1000),
        "item_kind": "task", "item_title": title, "kind": kind,
        "related_item_id": null, "member_user_id": null, "member_role": null,
        "created_at": "2026-12-19T08:00:00Z", "reactions": []
    })
}

fn object(id: &str, kind: &str, title: &str) -> Value {
    json!({
        "id": id, "kind": kind, "title": title, "description": null,
        "owner": { "type": "team", "team_id": HOME }, "team_visibility": "all",
        "created_by": ADA, "created_at": "2026-12-17T08:00:00Z",
        "updated_at": "2026-12-17T08:00:00Z", "last_touched_at": "2026-12-17T08:00:00Z",
        "archived_at": null, "deleted_at": null
    })
}

fn tk1_teams_are_listed_made_and_left() {
    let trial = on_teams(json!([
        team(HOME, "Ev", "admin"),
        team(OFFICE, "Ofis", "member")
    ]));
    trial.until(|trial| page(trial).get_teams().row_count() == 2);
    assert!(!trial.says("Bu bölüm sonraki sürümlerde gelecek."));
    assert!(trial.says("Ev"));
    assert!(trial.says("Ofis"));
    // Only those who run a team open its settings (`TK5`).
    assert!(trial.says("Ev ayarları"));
    assert!(!trial.says("Ofis ayarları"));

    trial
        .backend
        .reply("POST /teams", 201, team(OFFICE, "Spor", "admin"));
    trial.fill("Takım adı", "Spor");
    trial.press("Takım oluştur");
    trial.until(|trial| trial.backend.asked("POST /teams") == 1);
    assert_eq!(
        trial.backend.body("POST /teams"),
        json!({ "name": "Spor", "color": "#4f46e5" })
    );
    trial.until(|trial| trial.value("Takım adı").is_empty());

    // Leaving asks first.
    trial
        .backend
        .reply(&format!("POST /teams/{OFFICE}/leave"), 204, json!(null));
    trial.press("Ofis takımından ayrıl");
    assert!(trial.says("Ayrılınca bu takımın nesnelerine erişimin düşer. Nesneler takımda kalır."));
    assert_eq!(
        trial.backend.asked(&format!("POST /teams/{OFFICE}/leave")),
        0
    );
    trial.press("Evet, ayrıl");
    trial.until(|trial| trial.backend.asked(&format!("POST /teams/{OFFICE}/leave")) == 1);
}

fn tk2_an_invitation_makes_a_member_only_when_accepted() {
    let trial = start();
    trial.backend.set(
        "GET /team-invitations",
        json!([{ "team_id": HOME, "team_name": "Ev", "role": "member", "invited_by": MERT,
                 "invited_at": "2026-12-18T08:00:00Z" }]),
    );
    sign_in(&trial);
    trial.navigator.open(Screen::Teams);
    trial.until(|trial| page(trial).get_invitations().row_count() == 1);
    assert!(trial.says("Ev takımına Üye olarak davet edildin."));
    // Not a member yet: the team is not among theirs.
    assert_eq!(page(&trial).get_teams().row_count(), 0);
    trial
        .backend
        .reply(&format!("POST /teams/{HOME}/join"), 204, json!(null));
    trial.backend.set("GET /team-invitations", json!([]));
    trial
        .backend
        .set("GET /teams", json!([team(HOME, "Ev", "member")]));
    trial.press("Katıl: Ev takımına Üye olarak davet edildin.");
    trial.until(|trial| page(trial).get_teams().row_count() == 1);
    assert_eq!(page(&trial).get_invitations().row_count(), 0);
    assert_eq!(trial.backend.asked(&format!("POST /teams/{HOME}/join")), 1);
}

fn tk5_members_and_guests_see_no_settings() {
    for role in ["member", "guest"] {
        let trial = on_settings(role);
        // They have the board and the log, not the settings.
        trial.until(|trial| page(trial).get_sections().row_count() == 2);
        assert!(!page(&trial).get_no_access());
        assert!(trial.says("Pano"));
        assert!(!trial.says("Ayarlar"));
        assert_eq!(page(&trial).get_members().row_count(), 0);
        assert_eq!(trial.backend.asked(&format!("GET /teams/{HOME}/matrix")), 0);
        // Not even by asking for that part.
        page(&trial).invoke_section_chosen(2);
        assert_eq!(page(&trial).get_section(), 0);
    }
    // Outside the team the server says nothing more.
    let trial = on_teams(json!([]));
    trial
        .backend
        .refuse(&format!("GET /teams/{HOME}"), 404, "not_found");
    trial.backend.set("GET /notebooks", json!([]));
    trial.navigator.show_detail(Uuid::parse_str(HOME).unwrap());
    trial.until(|trial| page(trial).get_no_access());
    assert!(trial.says("Bu panoyu yalnız takımın üyeleri görür."));
    assert_eq!(page(&trial).get_goals().row_count(), 0);
    // The team's page is on the screen; back is the list.
    trial.press("Takımlara dön");
    trial.until(|trial| {
        trial.navigator.current()
            == Route {
                screen: Screen::Teams,
                detail: None,
            }
    });
}

fn tk3_an_admin_edits_the_matrix_and_saves_it() {
    let trial = on_settings("admin");
    trial.until(|trial| page(trial).get_matrix().row_count() == 3);
    assert!(page(&trial).get_admin());
    // The admin row is not edited; the others are.
    let roles: Vec<String> = page(&trial)
        .get_matrix()
        .iter()
        .map(|line| line.role.to_string())
        .collect();
    assert_eq!(roles, ["manager", "member", "guest"]);
    // Someone invited waits for their yes (`TK2`).
    assert!(trial.says("Davet bekliyor"));
    assert!(trial.says("zeynep"));
    assert!(!trial.says("Kaydet"));
    trial.press("Üye: Atama");
    trial.until(|trial| page(trial).get_matrix_dirty());
    // Pressed twice it is back where it was.
    trial.press("Üye: Atama");
    trial.until(|trial| !page(trial).get_matrix_dirty());
    trial.press("Üye: Atama");
    trial.press("Misafir: Düzenleme");
    trial.until(|trial| trial.says("Kaydet"));
    trial
        .backend
        .reply(&format!("PUT /teams/{HOME}/matrix"), 200, matrix());
    trial.press("Kaydet");
    trial.until(|trial| trial.backend.asked(&format!("PUT /teams/{HOME}/matrix")) == 1);
    let sent = trial.backend.body(&format!("PUT /teams/{HOME}/matrix"));
    assert_eq!(
        sent["roles"][2],
        rights("member", &["view", "edit"], &["create_items", "assign"])
    );
    assert_eq!(sent["roles"][3], rights("guest", &["view", "edit"], &[]));
    trial.until(|trial| !page(trial).get_matrix_dirty());

    // An admin changes roles and invites as any role.
    trial.backend.reply(
        &format!("PUT /teams/{HOME}/members/{MERT}/role"),
        204,
        json!(null),
    );
    page(&trial).invoke_set_role(MERT.into(), 1);
    trial.until(|trial| {
        trial
            .backend
            .asked(&format!("PUT /teams/{HOME}/members/{MERT}/role"))
            == 1
    });
    assert_eq!(
        trial
            .backend
            .body(&format!("PUT /teams/{HOME}/members/{MERT}/role")),
        json!({ "role": "manager" })
    );
    assert_eq!(page(&trial).get_invite_roles().row_count(), 4);
}

fn tk3_a_manager_reads_the_matrix_and_removes_members_only() {
    let trial = on_settings("manager");
    trial.until(|trial| page(trial).get_matrix().row_count() == 3);
    assert!(!page(&trial).get_admin());
    assert!(trial.says("Yetkileri yalnız adminler değiştirir."));
    trial.press("Üye: Atama");
    assert!(!page(&trial).get_matrix_dirty());
    // Managers change no roles and never invite admins.
    assert!(
        page(&trial)
            .get_members()
            .iter()
            .all(|line| !line.can_change)
    );
    assert_eq!(page(&trial).get_invite_roles().row_count(), 3);
    assert!(trial.says("mert adlı kişiyi takımdan çıkar"));
    trial.backend.reply(
        &format!("DELETE /teams/{HOME}/members/{MERT}"),
        204,
        json!(null),
    );
    trial.press("mert adlı kişiyi takımdan çıkar");
    trial.until(|trial| {
        trial
            .backend
            .asked(&format!("DELETE /teams/{HOME}/members/{MERT}"))
            == 1
    });

    // An invitation by name, as a member unless chosen otherwise; whether the name has an account
    // is not said.
    let invite = format!("POST /teams/{HOME}/invitations/by-username");
    trial.backend.reply(&invite, 204, json!(null));
    trial.fill("Davet edilecek kullanıcı adı", "@deniz");
    trial.press("Davet et");
    trial.until(|trial| page(trial).get_note() == TeamNote::InviteSent);
    assert_eq!(
        trial.backend.body(&invite),
        json!({ "username": "deniz", "role": "member" })
    );
    assert!(trial.says("Bu kullanıcı adının bir hesabı varsa davet gönderildi."));
    trial.backend.refuse(&invite, 422, "validation_failed");
    trial.fill("Davet edilecek kullanıcı adı", "ada");
    trial.press("Davet et");
    trial.until(|trial| page(trial).get_note() == TeamNote::Name);
}

fn tk3_the_last_admin_cannot_step_down() {
    let trial = on_settings("admin");
    trial.until(|trial| page(trial).get_members().row_count() == 3);
    // Admins are not removed by themselves here; leaving is on the list.
    assert!(!trial.says("ada (sen) adlı kişiyi takımdan çıkar"));
    trial.backend.refuse(
        &format!("PUT /teams/{HOME}/members/{ADA}/role"),
        422,
        "validation_failed",
    );
    page(&trial).invoke_set_role(ADA.into(), 1);
    trial.until(|trial| page(trial).get_note() == TeamNote::LastAdmin);
    assert!(trial.says("Takımın son admini ayrılamaz ya da rolünü bırakamaz."));
}

fn v12_team_tags_and_notebooks_are_made_here() {
    let trial = on_settings_with("admin", |trial| {
        trial.backend.set(
            "GET /tags",
            json!([{ "id": TAG, "team_id": HOME, "name": "acil", "color": null,
                 "created_at": "2026-12-01T08:00:00Z", "updated_at": "2026-12-01T08:00:00Z" }]),
        );
        trial.backend.set(
            "GET /notebooks",
            json!([{ "item": {
            "id": NOTEBOOK, "kind": "notebook", "title": "Tarifler", "description": null,
            "owner": { "type": "team", "team_id": HOME }, "team_visibility": "assignees",
            "created_by": ADA, "created_at": "2026-12-17T08:00:00Z",
            "updated_at": "2026-12-17T08:00:00Z", "last_touched_at": "2026-12-17T08:00:00Z",
            "archived_at": null, "deleted_at": null
        }, "is_default": false, "shared": true }]),
        );
    });
    trial.until(|trial| page(trial).get_tags().row_count() == 1);
    trial.until(|trial| page(trial).get_notebooks().row_count() == 1);
    assert!(trial.says("Tarifler"));
    assert!(trial.says("Seçili kişiler"));

    trial
        .backend
        .reply(&format!("POST /teams/{HOME}/tags"), 201, json!({}));
    trial.fill("Yeni takım etiketi", "ev işi");
    trial.press("Etiket ekle");
    trial.until(|trial| trial.backend.asked(&format!("POST /teams/{HOME}/tags")) == 1);
    assert_eq!(
        trial.backend.body(&format!("POST /teams/{HOME}/tags")),
        json!({ "name": "ev işi" })
    );

    // Who in the team sees the notebook is chosen when it is made (`V12`).
    trial
        .backend
        .reply(&format!("POST /teams/{HOME}/notebooks"), 201, json!({}));
    trial.until(|trial| !page(trial).get_busy());
    trial.fill("Yeni takım defteri", "Bütçe");
    trial.press("Seçili kişiler");
    trial.press("Defter oluştur");
    trial.until(|trial| {
        trial
            .backend
            .asked(&format!("POST /teams/{HOME}/notebooks"))
            == 1
    });
    assert_eq!(
        trial.backend.body(&format!("POST /teams/{HOME}/notebooks")),
        json!({ "title": "Bütçe", "visibility": "assignees" })
    );
}

fn tk6_the_board_shows_what_the_team_is_at() {
    const GOAL: &str = "0198f0a0-0000-7000-8000-0000000000c1";
    const ROUTINE: &str = "0198f0a0-0000-7000-8000-0000000000c2";
    const TASK: &str = "0198f0a0-0000-7000-8000-0000000000c3";
    let today = chrono::Local::now().date_naive();
    let trial = on_teams_with(json!([team(HOME, "Ev", "member")]), |trial| {
        trial.backend.set(
            &format!("GET /teams/{HOME}/dashboard?today={today}"),
            json!({
                "today": today,
                "goals": [{ "item": object(GOAL, "goal", "Maraton"), "start_date": "2026-12-01",
                            "end_date": "2027-01-31", "actual": 0.4, "expected": 0.5, "pace": 0.55 }],
                "routines": [{ "item": object(ROUTINE, "routine", "Bulaşık"), "scheduled": 7,
                               "complete": 5 }],
                "adherence_days": 7,
                "overdue": [{ "item": object(TASK, "task", "Fatura"), "due_date": "2026-12-15",
                              "done": 1, "total": 3 }]
            }),
        );
        trial.backend.set(
            &activity(&format!(r#"{{"team_ids":["{HOME}"]}}"#), 20, None),
            json!({ "items": [event(1, "completed", Some(MERT), "Bulaşık"),
                              event(2, "created", Some(ZEYNEP), "Fatura"),
                              event(3, "assigned", None, "Fatura")],
                    "next_cursor": null }),
        );
    });
    trial.backend.set(
        &format!("GET /teams/{HOME}"),
        json!({ "team": team(HOME, "Ev", "member"), "members": [
            member(ADA, "ada", "member", true),
            member(MERT, "mert", "admin", true)
        ] }),
    );
    trial
        .window
        .window()
        .set_size(slint::LogicalSize::new(900.0, 4000.0));
    trial.press("Ev panosu");
    trial.until(|trial| page(trial).get_goals().row_count() == 1);
    assert!(trial.says("Maraton"));
    let detail = |lines: slint::ModelRc<client_ui::teams::BoardLine>| {
        lines.row_data(0).unwrap().detail.to_string()
    };
    assert_eq!(
        detail(page(&trial).get_goals()),
        "Gerçekleşen %40 · tempo %55"
    );
    assert!(trial.says("Rutin uyumu (son 7 gün)"));
    assert_eq!(detail(page(&trial).get_routines()), "5/7 gün tamamlandı");
    assert!(detail(page(&trial).get_overdue()).ends_with("· 1/3 alt görev"));
    assert!(page(&trial).get_overdue().row_data(0).unwrap().late);
    trial.until(|trial| page(trial).get_latest().row_count() == 3);
    assert!(trial.says("mert, Bulaşık nesnesini tamamladı"));
    // Someone no longer in the team, and the system (`V13`).
    assert!(trial.says("Biri, Fatura nesnesini oluşturdu"));
    assert!(trial.says("Sistem, Fatura için birini sorumlu yaptı"));
    // An object opens over its own screen.
    trial.press("Fatura");
    trial.until(|trial| {
        trial.navigator.current()
            == Route {
                screen: Screen::Tasks,
                detail: Some(Uuid::parse_str(TASK).unwrap()),
            }
    });
}

fn a2_the_log_is_narrowed_and_read_a_page_at_a_time() {
    let all = format!(r#"{{"team_ids":["{HOME}"]}}"#);
    let first = activity(&all, 50, None);
    let second = activity(&all, 50, Some("next"));
    let mert = format!(r#"{{"team_ids":["{HOME}"],"people":["{MERT}"]}}"#);
    let narrowed = activity(&mert, 50, None);
    let trial = on_settings_with("admin", |trial| {
        trial.backend.set(
            &first,
            json!({ "items": [event(1, "completed", Some(MERT), "Bulaşık")], "next_cursor": "next" }),
        );
        trial.backend.set(
            &second,
            json!({ "items": [event(2, "created", Some(ADA), "Fatura")], "next_cursor": null }),
        );
        trial.backend.set(
            &narrowed,
            json!({ "items": [event(1, "completed", Some(MERT), "Bulaşık")], "next_cursor": null }),
        );
    });
    // Not read until the tab is opened.
    assert_eq!(trial.backend.asked(&first), 0);
    trial.press("Aktivite log'u");
    trial.until(|trial| page(trial).get_log().row_count() == 1);
    assert!(page(&trial).get_log_more());
    trial.press("Daha fazla göster");
    trial.until(|trial| page(trial).get_log().row_count() == 2);
    assert!(!page(&trial).get_log_more());
    assert!(trial.says("ada, Fatura nesnesini oluşturdu"));
    assert_eq!(trial.backend.asked(&second), 1);

    // Narrowed to one person: read anew from the first page.
    trial.press("Kişi: mert");
    trial.until(move |trial| trial.backend.asked(&narrowed) == 1);
    trial.until(|trial| page(trial).get_log().row_count() == 1);
    // Someone who is only invited is not among the people (`TK2`).
    assert_eq!(page(&trial).get_log_people().row_count(), 2);
    // Kinds and days narrow too; the server is asked with them.
    let kinds = activity(
        &format!(r#"{{"team_ids":["{HOME}"],"people":["{MERT}"],"kinds":["completed"]}}"#),
        50,
        None,
    );
    trial
        .backend
        .set(&kinds, json!({ "items": [], "next_cursor": null }));
    trial.press("Tür: Tamamlama");
    trial.until(move |trial| trial.backend.asked(&kinds) == 1);
    trial.until(|trial| trial.says("Eşleşen aktivite yok."));
}
