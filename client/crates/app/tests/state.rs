//! From a live event to the window (T8.2.5): the store works on its own threads, the interface
//! thread only draws, and only the rows that changed.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::rc::Rc;
use std::time::Duration;

use client_core::api::{Api, Platform};
use client_core::connection::{Connection, Timing};
use client_core::contracts::search::SearchHit;
use client_core::i18n::Locale;
use client_core::route::Screen;
use client_core::session::{Session, Token};
use client_core::state::{Query, Status, Store, Topic};
use client_testing::backend::Backend;
use client_ui::rows::Rows;
use client_ui::search::{FoundRow, Search};
use i_slint_backend_testing::ElementHandle;
use serde_json::{Value, json};
use slint::ComponentHandle;

const REQUEST: &str = "GET /search?q=a";

fn hits(titles: &[(u8, &str)]) -> Value {
    let hit = |(id, title): &(u8, &str)| {
        let id = format!("0198f0a0-0000-7000-8000-0000000000{id:02}");
        json!({
            "item": {
                "id": id, "kind": "task", "title": title, "description": null,
                "owner": { "type": "user", "user_id": id }, "team_visibility": null,
                "created_by": id, "created_at": "2026-12-01T00:00:00Z",
                "updated_at": "2026-12-01T00:00:00Z", "last_touched_at": "2026-12-01T00:00:00Z",
                "archived_at": null, "deleted_at": null
            },
            "field": "title", "snippet": null
        })
    };
    titles.iter().map(hit).collect()
}

#[test]
fn a_live_event_changes_the_list_in_the_window() {
    i_slint_backend_testing::init_integration_test_with_system_time();
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .build()
        .unwrap();
    let backend = runtime.block_on(Backend::start());
    backend.set(REQUEST, hits(&[(1, "Rapor"), (2, "Fatura")]));
    let session = Session::new();
    session.sign_in(Token::new("ada"));
    let api = Api::new(backend.origin(), Platform::MacOs, session).unwrap();
    let (store, _connection) = {
        let _inside = runtime.enter();
        let connection = Connection::start(api.clone(), Timing::default());
        let store = Store::start(api, &connection);
        runtime.block_on(backend.wait_live());
        (store, connection)
    };

    let (window, navigator) = client_app::shell(Locale::default()).unwrap();
    navigator.open(Screen::Tasks);
    let rows = Rc::new(Rows::new());
    // The palette's results draw the rows.
    window.global::<Search<'_>>().set_found(rows.model());
    window.global::<Search<'_>>().set_open(true);

    let query: Query<Vec<SearchHit>> = Query::new("/search").param("q", "a").about(Topic::Items);
    // Outside the runtime, as on the real interface thread.
    let mut observer = store.observe(&query);
    let handle = window.clone_strong();
    slint::spawn_local(async move {
        let shows = |text: &str| {
            ElementHandle::find_by_accessible_label(&handle, &format!("{text}, Görev")).count() == 1
        };
        let mut changed = false;
        while observer.changed().await {
            let snapshot = observer.snapshot();
            assert!(
                !matches!(snapshot.status, Status::Failed(_)),
                "{snapshot:?}"
            );
            let Some(hits) = snapshot.data else {
                continue;
            };
            rows.set(hits.iter().map(|hit| {
                let title = hit.item.title.as_str().into();
                let kind = "task".into();
                (
                    hit.item.id,
                    FoundRow {
                        title,
                        kind,
                        detail: "".into(),
                    },
                )
            }));
            if !changed && shows("Rapor") && shows("Fatura") {
                changed = true;
                backend.set(REQUEST, hits_after());
                let id = hits[0].item.id;
                backend.event("item.changed", json!({ "id": id, "kind": "task" }));
            } else if shows("Rapor 2") {
                assert!(shows("Fatura") && shows("Yeni") && !shows("Rapor"));
                slint::quit_event_loop().unwrap();
                return;
            }
        }
    })
    .unwrap();
    // A failure that would otherwise wait for ever.
    slint::Timer::single_shot(Duration::from_secs(20), || {
        panic!("the window did not change")
    });
    slint::run_event_loop_until_quit().unwrap();
}

fn hits_after() -> Value {
    hits(&[(3, "Yeni"), (1, "Rapor 2"), (2, "Fatura")])
}
