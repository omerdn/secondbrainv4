#![allow(clippy::unwrap_used)]

use proptest::prelude::*;
use uuid::Uuid;

use super::*;

const ID: &str = "0198f0a0-0000-7000-8000-000000000001";

fn id() -> Uuid {
    Uuid::parse_str(ID).unwrap()
}

#[test]
fn every_screen_has_an_address() {
    for screen in Screen::ALL {
        let route = Route::screen(screen);
        assert_eq!(route.address(), format!("routune://{}", screen.key()));
        assert_eq!(Route::parse(&route.address()), Some(route));
    }
}

#[test]
fn ux3_an_object_has_the_address_of_its_screen_and_its_id() {
    let route = Route {
        screen: Screen::Tasks,
        detail: Some(id()),
    };
    assert_eq!(route.address(), format!("routune://tasks/{ID}"));
    assert_eq!(Route::parse(&route.address()), Some(route));
}

#[test]
fn addresses_are_read_leniently_but_not_guessed() {
    let tasks = Some(Route::screen(Screen::Tasks));
    assert_eq!(Route::parse("routune://tasks/"), tasks);
    assert_eq!(Route::parse("ROUTUNE://tasks"), tasks);
    assert_eq!(Route::parse("routune://tasks?from=mail#top"), tasks);
    for wrong in [
        "",
        "routune://",
        "routune:/tasks",
        "https://tasks",
        "routune://Tasks",
        "routune://unknown",
        "routune://tasks/not-an-id",
        &format!("routune://tasks/{ID}/more"),
        // Today lists what lives elsewhere: nothing opens over it by id.
        &format!("routune://today/{ID}"),
    ] {
        assert_eq!(Route::parse(wrong), None, "{wrong}");
    }
}

#[test]
fn ux6_the_screens_are_in_their_groups_and_three_have_tabs() {
    let in_group = |group| {
        Screen::ALL
            .into_iter()
            .filter(|screen| screen.group() == group)
            .map(Screen::key)
            .collect::<Vec<_>>()
    };
    assert_eq!(
        in_group(Group::Focus),
        ["today", "tasks", "routines", "goals"]
    );
    assert_eq!(
        in_group(Group::Track),
        [
            "trackers",
            "session",
            "notebooks",
            "budget",
            "calories",
            "series",
            "books",
            "belongings"
        ]
    );
    assert_eq!(
        in_group(Group::Organize),
        ["teams", "friends", "templates", "tags", "views"]
    );
    assert_eq!(in_group(Group::Bottom), ["archive", "trash"]);
    assert_eq!(in_group(Group::Top), ["calendar", "notifications"]);
    let tabs: Vec<_> = Screen::ALL.into_iter().filter(|s| s.has_tab()).collect();
    assert_eq!(tabs, [Screen::Today, Screen::Tasks, Screen::Routines]);
    // Only the extra modules' screens come with a module (`M1`).
    let modules: Vec<_> = Screen::ALL.into_iter().filter_map(Screen::module).collect();
    assert_eq!(
        modules,
        ["budget", "calories", "series", "books", "belongings"]
    );
}

#[test]
fn back_retraces_the_steps_and_stops_at_the_first() {
    let mut history = History::default();
    assert!(!history.can_go_back());
    history.open(Screen::Tasks);
    history.show(id());
    history.open(Screen::Goals);
    assert_eq!(history.current(), Route::screen(Screen::Goals));
    assert!(history.back());
    assert_eq!(history.current().detail, Some(id()));
    assert!(history.back());
    assert_eq!(history.current(), Route::screen(Screen::Tasks));
    assert!(history.back());
    assert_eq!(history.current(), Route::screen(Screen::Today));
    // The system's back then leaves the app.
    assert!(!history.back());
}

#[test]
fn the_same_place_twice_is_one_step() {
    let mut history = History::default();
    history.open(Screen::Today);
    assert!(!history.can_go_back());
    history.open(Screen::Tasks);
    history.open(Screen::Tasks);
    assert!(history.back());
    assert!(!history.can_go_back());
}

#[test]
fn nothing_opens_over_a_screen_without_details() {
    let mut history = History::default();
    history.show(id());
    assert_eq!(history.current(), Route::screen(Screen::Today));
}

#[test]
fn ux3_a_link_opens_the_object_with_its_screen_behind() {
    let mut history = History::default();
    assert!(history.follow(&format!("routune://routines/{ID}")));
    assert_eq!(history.current().detail, Some(id()));
    history.close_detail();
    assert_eq!(history.current(), Route::screen(Screen::Routines));
    history.close_detail();
    assert_eq!(history.current(), Route::screen(Screen::Routines));
    assert!(history.back());
    assert_eq!(history.current(), Route::screen(Screen::Today));
    assert!(!history.follow("https://routune.dev"));
    assert_eq!(history.current(), Route::screen(Screen::Today));
}

#[test]
fn an_object_that_started_the_history_closes_onto_its_screen() {
    let route = Route {
        screen: Screen::Goals,
        detail: Some(id()),
    };
    let mut history = History::new(route);
    history.close_detail();
    assert_eq!(history.current(), Route::screen(Screen::Goals));
    assert!(!history.can_go_back());
}

#[test]
fn history_is_bounded() {
    let mut history = History::default();
    for step in 0..200 {
        history.open(if step % 2 == 0 {
            Screen::Tasks
        } else {
            Screen::Goals
        });
    }
    let mut steps = 0;
    while history.back() {
        steps += 1;
    }
    assert_eq!(steps, MOST - 1);
}

fn screen() -> impl Strategy<Value = Screen> {
    proptest::sample::select(Screen::ALL.to_vec())
}

fn route() -> impl Strategy<Value = Route> {
    (screen(), any::<u128>(), any::<bool>()).prop_map(|(screen, id, with)| Route {
        screen,
        detail: (with && screen.has_details()).then(|| Uuid::from_u128(id)),
    })
}

proptest! {
    #[test]
    fn an_address_reads_back_as_the_same_route(route in route()) {
        prop_assert_eq!(Route::parse(&route.address()), Some(route));
    }

    #[test]
    fn parsing_never_panics(text in ".*") {
        let _ = Route::parse(&text);
        let _ = Route::parse(&format!("routune://{text}"));
    }

    #[test]
    fn going_back_never_leaves_an_empty_history(steps in proptest::collection::vec((0u8..4, route()), 0..80)) {
        let mut history = History::default();
        for (step, route) in steps {
            match step {
                0 => history.open(route.screen),
                1 => { history.follow(&route.address()); }
                2 => { history.back(); }
                _ => history.close_detail(),
            }
            let _ = history.current();
            prop_assert!(history.0.len() <= MOST && !history.0.is_empty());
        }
    }
}
