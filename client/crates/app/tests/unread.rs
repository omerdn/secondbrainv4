//! The unread count on the navigation follows the server live (T8.4.1, PRD `BL1`).
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::time::Duration;

use client_core::api::{Api, Platform};
use client_core::connection::{Connection, Timing};
use client_core::i18n::Locale;
use client_core::session::{Session, Token};
use client_core::state::Store;
use client_testing::backend::Backend;
use client_ui::shell::Navigation;
use i_slint_backend_testing::ElementHandle;
use serde_json::json;
use slint::ComponentHandle;

const REQUEST: &str = "GET /notifications?read=false";

#[test]
fn bl1_the_badge_follows_new_notifications() {
    i_slint_backend_testing::init_integration_test_with_system_time();
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .build()
        .unwrap();
    let backend = runtime.block_on(Backend::start());
    backend.set(REQUEST, json!({ "notifications": [], "unread": 2 }));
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

    let window = client_app::window(Locale::default()).unwrap();
    client_app::navigation::follow_unread(&window, &store).unwrap();
    let handle = window.clone_strong();
    let mut step = 0;
    let check = slint::Timer::default();
    check.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(20),
        move || {
            let unread = handle.global::<Navigation<'_>>().get_unread();
            let says =
                |text: &str| ElementHandle::find_by_accessible_label(&handle, text).count() > 0;
            if step == 0 && unread == 2 {
                assert!(says("Bildirimler, 2 okunmamış"));
                step = 1;
                backend.set(REQUEST, json!({ "notifications": [], "unread": 3 }));
                backend.event(
                    "notification.new",
                    json!({ "id": "0198f0a0-0000-7000-8000-000000000001" }),
                );
            } else if step == 1 && unread == 3 {
                assert!(says("Bildirimler, 3 okunmamış"));
                slint::quit_event_loop().unwrap();
            }
        },
    );
    // A failure that would otherwise wait for ever.
    slint::Timer::single_shot(Duration::from_secs(20), || {
        panic!("the badge did not change")
    });
    slint::run_event_loop_until_quit().unwrap();
}
