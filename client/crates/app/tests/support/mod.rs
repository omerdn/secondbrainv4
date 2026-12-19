//! A window with the account pages and the status screens against a fake server, as the app has
//! them. Shared by the tests that need one.
#![allow(dead_code, clippy::expect_used, clippy::unwrap_used)]

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use client_app::Navigator;
use client_app::account::{self, Signing};
use client_core::api::Platform;
use client_core::i18n::Localization;
use client_core::preferences::DevicePreferences;
use client_testing::backend::Backend;
use client_ui::account::{Account, AccountPage};
use client_ui::shell::AppWindow;
use client_ui::status::{LinkState, Status};
use feature_settings::SettingsPanel;
use feature_sharing::SharingPanel;
use i_slint_backend_testing::{AccessibleRole, ElementHandle};
use serde_json::{Value, json};
use slint::ComponentHandle;
use tokio::runtime::Runtime;

pub(crate) struct Trial {
    pub(crate) window: AppWindow,
    pub(crate) navigator: Navigator,
    pub(crate) signing: Signing,
    pub(crate) backend: Backend,
    /// The addresses the app gave the browser.
    pub(crate) opened: Rc<RefCell<Vec<String>>>,
    /// This device's choices.
    pub(crate) preferences: DevicePreferences,
    _settings: SettingsPanel<AppWindow>,
    pub(crate) sharing: SharingPanel<AppWindow>,
    _detail: client_app::detail::DetailView,
    /// The filter the screens follow.
    pub(crate) filter: client_core::tags::TagFilter,
    _tags: feature_tags::TagsPanel<AppWindow>,
    _friends: feature_friends::FriendsPanel<AppWindow>,
    _notifications: feature_notifications::NotificationsPanel<AppWindow>,
    _teams: feature_teams::TeamsPanel<AppWindow>,
    _budget: feature_budget::BudgetPanel<AppWindow>,
    _lifestyle: feature_lifestyle::LifestylePanel<AppWindow>,
    _templates: feature_templates::TemplatesPanel<AppWindow>,
    _collections: client_app::collections::Collections,
    _search: feature_search::SearchPanel<AppWindow>,
    _tasks: client_app::tasks::Tasks,
    _routines: client_app::routines::Routines,
    _goals: client_app::goals::Goals,
    _trackers: client_app::trackers::Trackers,
    _calendar: feature_calendar::CalendarPanel<client_ui::shell::AppWindow>,
    _sessions: feature_sessions::SessionPanel<client_ui::shell::AppWindow>,
    pub(crate) today: feature_today::TodayPanel<client_ui::shell::AppWindow>,
    _wrapped: feature_today::WrappedPanel<AppWindow>,
    /// The images the app made: their SVG and name. Each is "saved" at once.
    pub(crate) images: Rc<RefCell<Vec<(String, String)>>>,
    pub(crate) notes: client_app::notes::Notes,
    pub(crate) clock: client_testing::TestClock,
    // Kept for the requests.
    _runtime: Runtime,
}

pub(crate) fn user() -> Value {
    json!({
        "id": "0198f0a0-0000-7000-8000-000000000001", "email": "ada@example.com",
        "username": "ada", "display_name": "ada", "avatar_url": null,
        "timezone": "Europe/Istanbul", "locale": "tr", "date_format": "dd.mm.yyyy",
        "created_at": "2026-12-01T00:00:00Z", "email_verified": true
    })
}

pub(crate) fn signed_in() -> Value {
    json!({ "user": user(), "token": "tok", "csrf_token": null, "expires_at": "2027-01-01T00:00:00Z" })
}

/// Signed out and connected, on the sign-in page.
/// Starts Slint's event loop for this test. It can be started once per process and all tests are
/// one program, so the test runs again, alone, in a process of its own: there this returns true
/// and the test goes on; here it returns false once that process has passed, and the test ends.
#[allow(clippy::print_stdout, clippy::print_stderr)] // libtest shows it when the test fails.
pub(crate) fn own_process() -> bool {
    const ALONE: &str = "ROUTUNE_TEST_ALONE";
    // libtest names a test's thread after the test.
    let name = std::thread::current()
        .name()
        .expect("a test thread has the test's name")
        .to_owned();
    if std::env::var(ALONE).is_ok_and(|alone| alone == name) {
        i_slint_backend_testing::init_integration_test_with_system_time();
        return true;
    }
    let run = std::process::Command::new(std::env::current_exe().unwrap())
        .args([name.as_str(), "--exact", "--test-threads=1", "--nocapture"])
        .env(ALONE, &name)
        .output()
        .unwrap();
    // Shown when the test fails, like any test's output.
    print!("{}", String::from_utf8_lossy(&run.stdout));
    eprint!("{}", String::from_utf8_lossy(&run.stderr));
    assert!(run.status.success(), "{name} failed in its own process");
    assert!(
        String::from_utf8_lossy(&run.stdout).contains("test result: ok. 1 passed"),
        "{name} did not run in its own process"
    );
    false
}

pub(crate) fn start() -> Rc<Trial> {
    let trial = start_with(Platform::MacOs, |_| {});
    trial.until(|trial| trial.link() == LinkState::Online);
    trial
}

/// Signed in as [`user`] and connected, in the app.
pub(crate) fn start_signed_in() -> Rc<Trial> {
    let trial = start();
    sign_in(&trial);
    trial
}

/// Signs in as [`user`] from the sign-in page.
pub(crate) fn sign_in(trial: &Rc<Trial>) {
    trial.backend.set("POST /auth/login", signed_in());
    trial.backend.set("GET /me", user());
    trial.fill("E-posta", "ada@example.com");
    trial.fill("Şifre", "secret");
    trial.press("Giriş yap");
    trial.until(|trial| trial.page() == AccountPage::None);
}

/// `prepare` sets the server up before the window asks it anything.
pub(crate) fn start_with(platform: Platform, prepare: impl FnOnce(&Backend)) -> Rc<Trial> {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .build()
        .unwrap();
    let backend = runtime.block_on(Backend::start());
    backend.set(
        "GET /legal",
        json!([
            { "kind": "privacy", "version": 2, "title": "Gizlilik Politikası" },
            { "kind": "kvkk", "version": 1, "title": "KVKK Aydınlatma Metni" },
            { "kind": "terms", "version": 3, "title": "Kullanım Koşulları" }
        ]),
    );
    // Nobody has tags unless a test gives them.
    backend.set("GET /tags", json!([]));
    backend.set("GET /teams", json!([]));
    backend.set("GET /team-invitations", json!([]));
    // No extra module is on unless a test turns one on.
    backend.set("GET /modules", json!([]));
    backend.set("GET /board", json!({ "columns": [] }));
    prepare(&backend);
    let localization = Localization::new(&["tr-TR".to_owned()]);
    let (window, navigator) = client_app::shell(localization.current()).unwrap();
    // Tall enough that every part of a detail is in view: what is scrolled away is not found.
    window
        .window()
        .set_size(slint::LogicalSize::new(900.0, 1600.0));
    let signing = account::start(
        &window,
        &navigator,
        &localization,
        &runtime,
        platform,
        backend.origin(),
        None,
    )
    .unwrap();
    let opened = Rc::new(RefCell::new(Vec::new()));
    let open = {
        let opened = Rc::clone(&opened);
        move |address: &str| opened.borrow_mut().push(address.to_owned())
    };
    client_app::status::start(
        &window,
        &signing.connection,
        &signing.api,
        &runtime,
        platform,
        "0.3.0",
        open,
    )
    .unwrap();
    let preferences = DevicePreferences::load(None);
    let settings = {
        let opened = Rc::clone(&opened);
        client_app::settings::start(
            &window,
            &signing,
            &runtime,
            backend.origin(),
            preferences.clone(),
            move |address: &str| opened.borrow_mut().push(address.to_owned()),
        )
    };
    let sharing = client_app::sharing::start(&window, &signing, &runtime);
    // Bugün's clock, which a test may move to the next day; the detail's line counts days by it.
    let clock = client_testing::TestClock::at("2026-12-17T09:00:00+03:00");
    let detail = client_app::detail::DetailView::start(
        &window,
        &navigator,
        &signing,
        runtime.handle(),
        sharing.clone(),
        Arc::new(clock.clone()),
    )
    .unwrap();
    let filter = client_core::tags::TagFilter::default();
    let tags = client_app::tags::start(&window, &signing, preferences.clone(), filter.clone());
    let friends = client_app::friends::start(&window, &navigator, &signing);
    let notifications = client_app::notifications::start(&window, &navigator, &signing);
    let teams = client_app::teams::start(&window, &navigator, &signing);
    let budget = client_app::budget::start(&window, &navigator, &signing);
    let lifestyle = client_app::lifestyle::start(&window, &navigator, &signing);
    let templates =
        client_app::templates::start(&window, &navigator, &signing, Arc::new(clock.clone()));
    let collections =
        client_app::collections::start(&window, &navigator, &signing, Arc::new(clock.clone()));
    let search = client_app::search::start(
        &window,
        &navigator,
        &signing,
        platform,
        preferences.clone(),
        &tags,
    );
    let toasts = client_ui::toasts::Toasts::new(&window);
    let routines = client_app::routines::start(
        &window,
        &navigator,
        &signing,
        &detail,
        filter.clone(),
        toasts.clone(),
        Arc::new(client_testing::TestClock::at("2026-12-17T09:00:00+03:00")),
    );
    let goals = client_app::goals::start(
        &window,
        &navigator,
        &signing,
        &detail,
        filter.clone(),
        toasts.clone(),
        Arc::new(client_testing::TestClock::at("2026-12-17T09:00:00+03:00")),
    );
    let trackers = client_app::trackers::start(
        &window,
        &navigator,
        &signing,
        &detail,
        filter.clone(),
        Arc::new(clock.clone()),
    );
    let calendar = client_app::calendar::start(
        &window,
        &navigator,
        &signing,
        filter.clone(),
        Arc::new(client_testing::TestClock::at("2026-12-17T09:00:00+03:00")),
    );
    let sessions = client_app::sessions::start(
        &window,
        &signing,
        runtime.handle(),
        toasts.clone(),
        Arc::new(client_core::clock::SystemClock),
    );
    let tasks = client_app::tasks::start(
        &window,
        &navigator,
        &signing,
        &detail,
        filter.clone(),
        toasts.clone(),
        Arc::new(client_core::clock::SystemClock),
    );
    let notes = client_app::notes::start(
        &window,
        &navigator,
        &signing,
        &runtime,
        sharing.clone(),
        preferences.clone(),
        toasts.clone(),
    );
    let today = client_app::today::start(
        &window,
        &navigator,
        &signing,
        &routines,
        &tasks,
        filter.clone(),
        toasts,
        Arc::new(clock.clone()),
    );
    let images = Rc::new(RefCell::new(Vec::new()));
    let made = Rc::clone(&images);
    let wrapped = client_app::today::start_wrapped(
        &window,
        &signing,
        Rc::new(move |svg, name, answer| {
            let file = format!("{name}.png");
            made.borrow_mut().push((svg, name));
            answer(feature_today::Outcome::Saved(file));
        }),
    );
    window.show().unwrap();
    let trial = Rc::new(Trial {
        window,
        navigator,
        signing,
        backend,
        opened,
        preferences,
        _settings: settings,
        sharing,
        _detail: detail,
        filter,
        _tags: tags,
        _friends: friends,
        _notifications: notifications,
        _teams: teams,
        _budget: budget,
        _lifestyle: lifestyle,
        _templates: templates,
        _collections: collections,
        _search: search,
        _tasks: tasks,
        _routines: routines,
        _goals: goals,
        _trackers: trackers,
        _calendar: calendar,
        _sessions: sessions,
        today,
        _wrapped: wrapped,
        images,
        notes,
        clock,
        _runtime: runtime,
    });
    trial.until(|trial| trial.page() == AccountPage::Login);
    trial
}

impl Trial {
    pub(crate) fn page(&self) -> AccountPage {
        self.window.global::<Account<'_>>().get_page()
    }

    pub(crate) fn link(&self) -> LinkState {
        self.window.global::<Status<'_>>().get_link()
    }

    pub(crate) fn update_required(&self) -> bool {
        self.window.global::<Status<'_>>().get_update_required()
    }

    /// Runs the window until `done`, at most 10 seconds.
    #[track_caller]
    pub(crate) fn until(self: &Rc<Self>, done: impl Fn(&Self) -> bool + 'static) {
        let done = Rc::new(done);
        let started = Instant::now();
        while !done(self) {
            assert!(
                started.elapsed() < Duration::from_secs(10),
                "the window did not get there"
            );
            // One short turn of the event loop; a quit left over from an earlier turn only makes
            // it shorter.
            let turn = slint::Timer::default();
            let check = {
                let (done, trial) = (Rc::clone(&done), Rc::clone(self));
                move || {
                    if done(&trial) {
                        let _ = slint::quit_event_loop();
                    }
                }
            };
            turn.start(slint::TimerMode::Repeated, Duration::from_millis(10), check);
            let stop = slint::Timer::default();
            stop.start(
                slint::TimerMode::SingleShot,
                Duration::from_millis(200),
                || {
                    let _ = slint::quit_event_loop();
                },
            );
            slint::run_event_loop_until_quit().unwrap();
        }
    }

    pub(crate) fn says(&self, text: &str) -> bool {
        ElementHandle::find_by_accessible_label(&self.window, text)
            .any(|element| element.accessible_role() != Some(AccessibleRole::None))
    }

    pub(crate) fn field(&self, label: &str) -> ElementHandle {
        ElementHandle::find_by_accessible_label(&self.window, label)
            .find(|element| element.accessible_role() == Some(AccessibleRole::TextInput))
            .unwrap_or_else(|| panic!("no field {label}"))
    }

    pub(crate) fn value(&self, label: &str) -> String {
        self.field(label)
            .accessible_value()
            .unwrap_or_default()
            .to_string()
    }

    /// Runs the window for a while.
    pub(crate) fn pause(self: &Rc<Self>, length: Duration) {
        let end = Instant::now() + length;
        self.until(move |_| Instant::now() >= end);
    }

    pub(crate) fn fill(&self, label: &str, value: &str) {
        self.field(label).set_accessible_value(value);
    }

    pub(crate) fn press(&self, label: &str) {
        let found = ElementHandle::find_by_accessible_label(&self.window, label)
            .find(|element| {
                matches!(
                    element.accessible_role(),
                    Some(AccessibleRole::Button | AccessibleRole::Checkbox | AccessibleRole::Tab)
                )
            })
            .unwrap_or_else(|| panic!("no button {label}"));
        found.invoke_accessible_default_action();
    }

    pub(crate) fn problem(&self, label: &str) -> String {
        self.field(label)
            .accessible_description()
            .unwrap_or_default()
            .to_string()
    }
}
