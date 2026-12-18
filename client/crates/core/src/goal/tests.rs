use chrono::{DateTime, NaiveDate, Utc};
use contracts::items::Owner;
use proptest::prelude::*;

use super::*;

fn date(month: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, month, day).unwrap()
}

fn item(kind: &str) -> Item {
    let at: DateTime<Utc> = "2026-12-01T08:00:00Z".parse().unwrap();
    Item {
        id: Uuid::new_v4(),
        kind: kind.to_owned(),
        title: kind.to_owned(),
        description: None,
        owner: Owner::User {
            user_id: Uuid::from_u128(1),
        },
        team_visibility: None,
        created_by: Uuid::from_u128(1),
        created_at: at,
        updated_at: at,
        last_touched_at: at,
        archived_at: None,
        deleted_at: None,
    }
}

fn goal(start: NaiveDate, end: NaiveDate, completed: bool) -> Goal {
    Goal {
        item: item("goal"),
        start_date: start,
        end_date: end,
        completed_at: completed.then(|| "2026-12-10T08:00:00Z".parse().unwrap()),
        links: Vec::new(),
        pending_access: Vec::new(),
    }
}

#[test]
fn d11_a_completed_goal_is_on_its_tab_whatever_its_dates() {
    let today = date(12, 17);
    let running = goal(date(12, 1), date(12, 31), false);
    assert_eq!(phase(&running, today), Phase::Running);
    assert_eq!(
        phase(&goal(date(12, 1), date(12, 17), false), today),
        Phase::Running
    );
    assert_eq!(
        phase(&goal(date(11, 1), date(12, 16), false), today),
        Phase::Ended
    );
    assert_eq!(
        phase(&goal(date(11, 1), date(12, 16), true), today),
        Phase::Completed
    );
    assert_eq!(
        phase(&goal(date(12, 1), date(12, 31), true), today),
        Phase::Completed
    );
    for tab in Phase::ALL {
        assert_eq!(Phase::at(tab.index()), Some(tab));
    }
    assert_eq!(Phase::at(3), None);
}

#[test]
fn the_card_says_the_time_left() {
    let today = date(12, 17);
    assert_eq!(
        left(&goal(date(12, 1), date(12, 31), false), today),
        Left::Days(14)
    );
    assert_eq!(
        left(&goal(date(12, 1), date(12, 17), false), today),
        Left::LastDay
    );
    assert_eq!(
        left(&goal(date(12, 1), date(12, 16), false), today),
        Left::Ended
    );
    assert_eq!(
        left(&goal(date(12, 1), date(12, 31), true), today),
        Left::Completed
    );
}

#[test]
fn d4_percentages_and_the_pace_tone() {
    assert_eq!(percent(0.3), 30);
    assert_eq!(percent(0.955), 96);
    assert_eq!(percent(-0.2), 0);
    assert_eq!(percent(1.5), 150);
    assert_eq!(percent(25.0), 1000);
    assert_eq!(percent(f64::NAN), 0);
    assert_eq!(pace_tone(1.0), PaceTone::Ahead);
    assert_eq!(pace_tone(1.4), PaceTone::Ahead);
    assert_eq!(pace_tone(0.8), PaceTone::OnTrack);
    assert_eq!(pace_tone(0.79), PaceTone::Behind);
}

#[test]
fn d2_links_are_counted_by_kind() {
    let link = |kind: &str| GoalLink {
        item: item(kind),
        contributes: kind != "page",
    };
    let counts = link_counts(&[
        link("task"),
        link("task"),
        link("routine"),
        link("tracker"),
        link("page"),
    ]);
    assert_eq!(
        counts,
        LinkCounts {
            tasks: 2,
            routines: 1,
            other: 2
        }
    );
    assert_eq!(counts.total(), 5);
    assert_eq!(link_counts(&[]).total(), 0);
}

#[test]
fn d1_d7_both_dates_are_required_and_only_changes_are_sent() {
    let start = Some(date(12, 1));
    let end = Some(date(12, 31));
    assert_eq!(dates_problem(start, end), None);
    assert_eq!(dates_problem(None, end), Some(DatesProblem::StartMissing));
    assert_eq!(dates_problem(start, None), Some(DatesProblem::EndMissing));
    assert_eq!(
        dates_problem(end, start),
        Some(DatesProblem::EndBeforeStart)
    );
    assert_eq!(dates_problem(start, start), None);

    let current = goal(date(12, 1), date(12, 31), false);
    assert!(dates_patch(&current, date(12, 1), date(12, 31)).is_none());
    let moved = dates_patch(&current, date(12, 1), date(1, 15)).unwrap();
    assert_eq!(moved.start_date, None);
    assert_eq!(moved.end_date, Some(date(1, 15)));
    let both = dates_patch(&current, date(11, 20), date(12, 20)).unwrap();
    assert_eq!(
        (both.start_date, both.end_date),
        (Some(date(11, 20)), Some(date(12, 20)))
    );
}

proptest! {
    #[test]
    fn every_goal_sits_on_exactly_the_tab_its_end_and_completion_say(
        length in 0_i64..60,
        back in -60_i64..60,
        completed: bool,
    ) {
        let start = date(6, 1);
        let end = start + chrono::Duration::days(length);
        let today = end + chrono::Duration::days(back);
        let tab = phase(&goal(start, end, completed), today);
        let expected = if completed {
            Phase::Completed
        } else if back > 0 {
            Phase::Ended
        } else {
            Phase::Running
        };
        prop_assert_eq!(tab, expected);
    }

    #[test]
    fn a_patch_never_sends_a_date_that_did_not_change(
        start_shift in -5_i64..5,
        end_shift in -5_i64..5,
    ) {
        let current = goal(date(6, 1), date(6, 30), false);
        let start = current.start_date + chrono::Duration::days(start_shift);
        let end = current.end_date + chrono::Duration::days(end_shift);
        match dates_patch(&current, start, end) {
            None => prop_assert!(start_shift == 0 && end_shift == 0),
            Some(patch) => {
                prop_assert_eq!(patch.start_date.is_some(), start_shift != 0);
                prop_assert_eq!(patch.end_date.is_some(), end_shift != 0);
            }
        }
    }
}

mod linking {
    use super::*;
    use crate::api::ApiError;
    use crate::contracts::goals::PendingAccess;

    fn link(item: &Item) -> GoalLink {
        GoalLink {
            item: item.clone(),
            contributes: item.kind != "page",
        }
    }

    #[test]
    fn d2_only_linkable_objects_not_linked_yet_are_offered() {
        let task = item("task");
        let page = item("page");
        let goal_item = item("goal");
        let notebook = item("notebook");
        let mut gone = item("routine");
        gone.deleted_at = Some("2026-12-10T08:00:00Z".parse().unwrap());
        let mut linked = item("tracker");
        linked.title = "Su".to_owned();
        let all = vec![
            task.clone(),
            page.clone(),
            goal_item,
            notebook,
            gone,
            linked.clone(),
        ];
        let offered: Vec<Uuid> = link_candidates(&all, &[link(&linked)], "")
            .iter()
            .map(|item| item.id)
            .collect();
        assert_eq!(offered, [task.id, page.id]);
        assert_eq!(link_candidates(&all, &[], "SU").len(), 1);
    }

    fn refused(code: &str) -> ApiError {
        let body = format!(
            r#"{{"error":{{"code":"validation_failed","message":"x","fields":[{{"field":"item_id","code":"{code}","message":"x"}}]}}}}"#
        );
        ApiError::from_answer(
            reqwest::StatusCode::UNPROCESSABLE_ENTITY,
            None,
            body.as_bytes(),
        )
    }

    #[test]
    fn d8_a_refusal_names_its_condition() {
        assert_eq!(
            link_refusal(&refused("not_goal_manager")),
            Some(LinkRefusal::NotManager)
        );
        assert_eq!(
            link_refusal(&refused("outside_goal")),
            Some(LinkRefusal::OutsideGoal)
        );
        assert_eq!(
            link_refusal(&refused("members_differ")),
            Some(LinkRefusal::MembersDiffer)
        );
        assert_eq!(link_refusal(&refused("required")), None);
    }

    #[test]
    fn d10_v9_only_visible_links_say_who_waits() {
        let task = item("task");
        let hidden = Uuid::from_u128(99);
        let mut goal = goal(date(12, 1), date(12, 31), false);
        goal.links = vec![link(&task)];
        let (ayse, mert) = (Uuid::from_u128(5), Uuid::from_u128(6));
        goal.pending_access = vec![
            PendingAccess {
                user_id: ayse,
                item_id: task.id,
            },
            PendingAccess {
                user_id: mert,
                item_id: hidden,
            },
        ];
        assert_eq!(waiting(&goal, task.id), [ayse]);
        assert!(waiting(&goal, hidden).is_empty());
    }

    #[test]
    fn d3_every_counting_link_weighs_the_same() {
        let (task, routine, page) = (item("task"), item("routine"), item("page"));
        let links = vec![link(&task), link(&routine), link(&page)];
        assert_eq!(share_of(&links, task.id), Some(0.5));
        assert_eq!(share_of(&links, page.id), None);
        assert_eq!(share_of(&links, Uuid::from_u128(1)), None);
    }
}

mod wizard {
    use super::*;
    use crate::goal::form::{Draft, PickKind, Problem, Step};

    #[test]
    fn ux11_d1_each_step_checks_its_own_fields() {
        let mut draft = Draft::new(date(12, 18));
        assert_eq!(draft.check(Step::Text), [Problem::NoTitle]);
        assert_eq!(
            draft.check(Step::Dates),
            [Problem::Dates(DatesProblem::EndMissing)]
        );
        assert!(draft.check(Step::Pick(PickKind::Task)).is_empty());
        assert_eq!(draft.check(Step::Review).len(), 2);
        draft.title = "  Kitap  ".to_owned();
        draft.end = Some(date(12, 1));
        assert_eq!(
            draft.check(Step::Review),
            [Problem::Dates(DatesProblem::EndBeforeStart)]
        );
        assert_eq!(Problem::NoTitle.step(), Step::Text);
        draft.end = Some(date(12, 31));
        assert!(draft.check(Step::Review).is_empty());
        let request = draft.request();
        assert_eq!(request.title, "Kitap");
        assert_eq!(request.description, None);
        assert_eq!(
            (request.start_date, request.end_date),
            (Some(date(12, 18)), Some(date(12, 31)))
        );
        for step in Step::ALL {
            assert_eq!(Step::at(step.index()), Some(step));
        }
    }

    #[test]
    fn d8_picks_toggle_and_link_in_step_order() {
        let mut draft = Draft::default();
        let (tracker, task, routine) = (item("tracker"), item("task"), item("routine"));
        draft.toggle(PickKind::Tracker, &tracker);
        draft.toggle(PickKind::Task, &task);
        draft.toggle(PickKind::Routine, &routine);
        assert_eq!(draft.links(), [task.id, routine.id, tracker.id]);
        assert_eq!(draft.picked(PickKind::Task), ["task"]);
        draft.toggle(PickKind::Task, &task);
        assert!(!draft.is_picked(task.id));
        assert_eq!(draft.links(), [routine.id, tracker.id]);
    }
}
