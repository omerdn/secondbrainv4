//! Moving between screens (T8.4.1, PRD `UX3`, `UX6`): the sidebar and the top bar on a wide screen,
//! the tabs and the drawer on a narrow one, addresses, back, and a page that survives a resize.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::time::Duration;

use client_app::Navigator;
use client_core::i18n::Locale;
use client_core::route::{Group, Route, Screen};
use client_testing::ui::{self, AccessibleRole, Shape};
use client_ui::shell::{AppWindow, Navigation};
use slint::ComponentHandle;
use slint::platform::{Key, WindowEvent};
use uuid::Uuid;

const ID: &str = "0198f0a0-0000-7000-8000-000000000001";

fn settle() {
    ui::advance(Duration::from_millis(600));
}

fn open(shape: Shape) -> (AppWindow, Navigator) {
    ui::start();
    let (window, navigator) = client_app::shell(Locale::default()).unwrap();
    ui::set_shape(&window, shape);
    window.show().unwrap();
    settle();
    (window, navigator)
}

/// The controls with this name, not the texts that only say it.
fn controls(window: &AppWindow, label: &str) -> Vec<ui::ElementHandle> {
    ui::elements(window, label)
        .into_iter()
        .filter(|element| {
            matches!(
                element.accessible_role(),
                Some(AccessibleRole::Button | AccessibleRole::Tab)
            )
        })
        .collect()
}

fn control(window: &AppWindow, label: &str) -> ui::ElementHandle {
    let found = controls(window, label);
    assert_eq!(found.len(), 1, "controls called {label:?}");
    found.into_iter().next().unwrap()
}

fn press(window: &AppWindow, key: Key) -> bool {
    let text = key.into();
    let result = window
        .window()
        .dispatch_event_with_result(WindowEvent::KeyPressed { text })
        .unwrap();
    let _ = window
        .window()
        .dispatch_event_with_result(WindowEvent::KeyReleased { text: key.into() });
    settle();
    result == slint::platform::WindowEventDispatchResult::Accepted
}

fn detail_open(window: &AppWindow) -> bool {
    ui::elements(window, "Kapat")
        .iter()
        .any(|element| element.accessible_role() == Some(AccessibleRole::Button))
}

#[test]
fn ux6_the_sidebar_has_three_groups_and_the_quiet_bottom() {
    let (window, navigator) = open(Shape::Wide);
    for group in ["Odak", "Takip", "Düzen"] {
        assert!(!ui::elements(&window, group).is_empty(), "{group}");
    }
    let navigation = window.global::<Navigation<'_>>();
    let label_of = |screen: Screen| navigation.invoke_label_of(screen.key().into());
    // Every screen has its name, not its key.
    for screen in Screen::ALL {
        assert_ne!(label_of(screen), screen.key(), "{screen:?}");
    }
    for screen in Screen::ALL
        .into_iter()
        .filter(|s| s.key() != "calendar" && s.module().is_none())
    {
        let _ = control(&window, &label_of(screen));
    }
    // The screen of a module is there only while the module is on (`M1`).
    assert!(controls(&window, &label_of(Screen::Budget)).is_empty());
    navigator.set_modules(vec!["budget".into()]);
    settle();
    let _ = control(&window, &label_of(Screen::Budget));
    navigator.set_modules(Vec::new());
    settle();
    assert!(controls(&window, &label_of(Screen::Budget)).is_empty());
}

#[test]
fn a_screen_opens_from_the_sidebar_and_from_the_top_bar() {
    let (window, navigator) = open(Shape::Wide);
    assert_eq!(navigator.current(), Route::screen(Screen::Today));
    let goals = control(&window, "Hedefler");
    ui::click(&goals);
    settle();
    assert_eq!(navigator.address(), "routune://goals");
    assert_eq!(goals.accessible_item_selected(), Some(true));
    ui::click(&control(&window, "Takvim"));
    settle();
    assert_eq!(navigator.current(), Route::screen(Screen::Calendar));
    ui::click(&control(&window, "Bildirimler"));
    settle();
    assert_eq!(navigator.current(), Route::screen(Screen::Notifications));
}

#[test]
fn ux3_an_address_opens_the_object_over_its_screen_and_back_closes_it() {
    let (window, navigator) = open(Shape::Wide);
    assert!(navigator.follow(&format!("routune://tasks/{ID}")));
    settle();
    assert!(detail_open(&window));
    assert_eq!(navigator.address(), format!("routune://tasks/{ID}"));
    // Esc is the panel's: it closes, and the history steps back with it.
    assert!(press(&window, Key::Escape));
    assert!(!detail_open(&window));
    assert_eq!(navigator.current(), Route::screen(Screen::Tasks));
    assert!(!navigator.follow("routune://nowhere"));
    assert_eq!(navigator.current(), Route::screen(Screen::Tasks));
}

#[test]
fn the_object_closes_with_its_own_button() {
    let (window, navigator) = open(Shape::Wide);
    navigator.open(Screen::Routines);
    navigator.show_detail(Uuid::parse_str(ID).unwrap());
    // The panel comes in once it is drawn.
    let _ = window.window().take_snapshot();
    settle();
    ui::click(&control(&window, "Kapat"));
    settle();
    assert_eq!(navigator.current(), Route::screen(Screen::Routines));
}

#[test]
fn the_systems_back_retraces_the_steps_then_leaves_the_app() {
    let (window, navigator) = open(Shape::Narrow);
    navigator.open(Screen::Tasks);
    navigator.open(Screen::Goals);
    settle();
    // Android's back.
    assert!(press(&window, Key::Back));
    assert_eq!(navigator.current(), Route::screen(Screen::Tasks));
    assert!(press(&window, Key::Back));
    assert_eq!(navigator.current(), Route::screen(Screen::Today));
    // Nothing left: unhandled, so Android closes the app.
    assert!(!press(&window, Key::Back));
}

#[test]
fn back_on_a_narrow_screen_has_a_button_when_there_is_somewhere_to_go() {
    let (window, navigator) = open(Shape::Narrow);
    assert!(controls(&window, "Geri").is_empty());
    navigator.open(Screen::Goals);
    settle();
    ui::click(&control(&window, "Geri"));
    settle();
    assert_eq!(navigator.current(), Route::screen(Screen::Today));
}

#[test]
fn ux6_a_narrow_screen_has_tabs_and_the_rest_in_the_drawer() {
    let (window, navigator) = open(Shape::Narrow);
    // No sidebar: Hedefler is only in the drawer.
    assert!(controls(&window, "Hedefler").is_empty());
    ui::click(&control(&window, "Görevler"));
    settle();
    assert_eq!(navigator.current(), Route::screen(Screen::Tasks));
    let more = control(&window, "Daha fazla");
    ui::click(&more);
    settle();
    assert_eq!(more.accessible_item_selected(), Some(true));
    ui::click(&control(&window, "Hedefler"));
    settle();
    assert_eq!(navigator.current(), Route::screen(Screen::Goals));
    // The drawer closed; "Daha fazla" stands for the screens without a tab.
    assert!(controls(&window, "Hedefler").is_empty());
    assert_eq!(more.accessible_item_selected(), Some(true));
}

#[test]
fn what_is_open_stays_when_the_window_changes_width() {
    let (window, navigator) = open(Shape::Wide);
    navigator.open(Screen::Tasks);
    navigator.show_detail(Uuid::parse_str(ID).unwrap());
    settle();
    let row = ui::element(&window, "Hızlı filtreler");
    for shape in [Shape::Narrow, Shape::Wide, Shape::Narrow] {
        ui::set_shape(&window, shape);
        settle();
        assert!(row.is_valid(), "the page was made again at {shape:?}");
        assert!(detail_open(&window), "{shape:?}");
        assert_eq!(navigator.address(), format!("routune://tasks/{ID}"));
    }
}

#[test]
fn ux1_the_keyboard_reaches_everything_in_reading_order() {
    keyboard_in(Shape::Wide);
}

#[test]
fn ux1_the_keyboard_reaches_everything_in_reading_order_on_a_narrow_screen() {
    keyboard_in(Shape::Narrow);
}

fn keyboard_in(shape: Shape) {
    let (window, _) = open(shape);
    let order = ui::tab_order(&window);
    assert_eq!(
        ui::out_of_keyboard_reach(&window, &order),
        Vec::<String>::new(),
        "{shape:?}"
    );
    // The sidebar is read first, then the page with its top bar: each in its own order.
    let navigation = window.global::<Navigation<'_>>();
    let in_sidebar = |label: &String| {
        shape == Shape::Wide
            && Screen::ALL
                .into_iter()
                .filter(|screen| screen.group() != Group::Top)
                .any(|screen| navigation.invoke_label_of(screen.key().into()) == label)
    };
    let (sidebar, page): (Vec<String>, Vec<String>) = order.into_iter().partition(in_sidebar);
    for region in [sidebar, page] {
        assert_eq!(
            ui::against_reading_order(&window, &region),
            Vec::<String>::new(),
            "{shape:?}: {region:?}"
        );
    }
}
