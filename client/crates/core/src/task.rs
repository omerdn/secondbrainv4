//! Creating a task and changing it in its detail (T8.5.2, PRD `G1`, `G2`, `G4`, `D8`, `D12`,
//! `UX2`, `UX11`). What the wizard checks before it goes on, what the server hears, which goals a
//! new task may go to, and how a step is assigned. No Slint here.

use chrono::{Datelike, NaiveDate, Weekday};
use uuid::Uuid;

use crate::contracts::access::{Explanation, Permission};
use crate::contracts::items::{Item, ItemFilter, ItemMember, ItemMembers, Owner};
use crate::contracts::page::Page;
use crate::contracts::tasks::{
    CreateSubtaskRequest, CreateTaskRequest, TaskView, UpdateTaskRequest,
};
use crate::state::{Query, Topic};

/// Most characters in a step's title, as the server allows.
pub const STEP_MAX_CHARS: usize = 500;

/// What is typed in the new task window.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Draft {
    pub title: String,
    pub description: String,
    pub start: Option<NaiveDate>,
    pub due: Option<NaiveDate>,
    /// One per row, blank ones too; they are left out when sending.
    pub steps: Vec<String>,
}

/// What keeps a field from being accepted, said next to it (`UX2`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Problem {
    /// The title is empty.
    NoTitle,
    /// No step is written (`G2`).
    NoStep,
    /// The task would end before it starts.
    DueBeforeStart,
}

impl Draft {
    /// The step titles the task is created with: blank rows left out.
    pub fn step_titles(&self) -> Vec<String> {
        self.steps
            .iter()
            .map(|step| step.trim())
            .filter(|step| !step.is_empty())
            .map(str::to_owned)
            .collect()
    }

    /// What is wrong with the title and the description step.
    pub fn text_problem(&self) -> Option<Problem> {
        self.title.trim().is_empty().then_some(Problem::NoTitle)
    }

    /// What is wrong with the steps: a task has at least one (`G2`).
    pub fn steps_problem(&self) -> Option<Problem> {
        self.step_titles().is_empty().then_some(Problem::NoStep)
    }

    /// What is wrong with the dates. Both are optional (`G1`).
    pub fn dates_problem(&self) -> Option<Problem> {
        dates_problem(self.start, self.due)
    }

    /// The first problem, in the order of the steps: where the wizard goes back to.
    pub fn first_problem(&self) -> Option<(usize, Problem)> {
        [
            (0, self.text_problem()),
            (1, self.steps_problem()),
            (2, self.dates_problem()),
        ]
        .into_iter()
        .find_map(|(step, problem)| problem.map(|problem| (step, problem)))
    }

    /// The request for the new task; nothing is created from the title alone (`G2`).
    pub fn request(&self) -> CreateTaskRequest {
        let description = self.description.trim();
        CreateTaskRequest {
            team: None,
            title: self.title.trim().to_owned(),
            description: (!description.is_empty()).then(|| description.to_owned()),
            start_date: self.start,
            due_date: self.due,
            subtasks: Some(
                self.step_titles()
                    .into_iter()
                    .map(|title| CreateSubtaskRequest { title })
                    .collect(),
            ),
        }
    }
}

/// A due day before the start day.
pub fn dates_problem(start: Option<NaiveDate>, due: Option<NaiveDate>) -> Option<Problem> {
    match (start, due) {
        (Some(start), Some(due)) if due < start => Some(Problem::DueBeforeStart),
        _ => None,
    }
}

/// Moves the row at `index` by `by` places, if it stays inside; the rows' order is the steps'.
pub fn move_row<T>(rows: &mut [T], index: usize, by: i32) -> bool {
    let Some(to) = index.checked_add_signed(by as isize) else {
        return false;
    };
    if index >= rows.len() || to >= rows.len() || to == index {
        return false;
    }
    if to > index {
        rows[index..=to].rotate_left(1);
    } else {
        rows[to..=index].rotate_right(1);
    }
    true
}

/// The due days offered with one press: today, tomorrow, and the coming Saturday from Monday to
/// Thursday.
pub fn quick_due(today: NaiveDate) -> Vec<NaiveDate> {
    let mut days = vec![today];
    days.extend(today.succ_opt());
    let from_monday = today.weekday().num_days_from_monday();
    if from_monday <= Weekday::Thu.num_days_from_monday() {
        let to_saturday = u64::from(Weekday::Sat.num_days_from_monday() - from_monday);
        days.extend(today.checked_add_days(chrono::Days::new(to_saturday)));
    }
    days
}

/// Only the dates that changed; `None` when nothing did.
pub fn dates_patch(
    task: &TaskView,
    start: Option<NaiveDate>,
    due: Option<NaiveDate>,
) -> Option<UpdateTaskRequest> {
    let start_changed = start != task.start_date;
    let due_changed = due != task.due_date;
    (start_changed || due_changed).then(|| UpdateTaskRequest {
        start_date: start_changed.then_some(start),
        due_date: due_changed.then_some(due),
    })
}

/// Open goals that a new personal task may go to (`D11`, `D12`): personal ones. Which of those
/// the user may link to is the server's to say (`D8`).
pub fn open_goals() -> Query<Page<Item>> {
    let filter = ItemFilter {
        kinds: Some(vec!["goal".to_owned()]),
        statuses: Some(vec!["open".to_owned()]),
        ..ItemFilter::default()
    };
    Query::new("/items/filter")
        .param("filter", serde_json::to_string(&filter).unwrap_or_default())
        .param("limit", "200")
        .about(Topic::kind("goal"))
}

/// The goals to offer: personal ones only, since a new task is personal. The user's own can
/// always take it (`D8` K1, K3); for another's goal `may_link` says whether the user may link to
/// it, as the server explains it.
pub fn offered_goals(goals: &[Item], me: Uuid, may_link: impl Fn(Uuid) -> bool) -> Vec<&Item> {
    goals
        .iter()
        .filter(|goal| goal.kind == "goal" && goal.deleted_at.is_none())
        .filter(|goal| match goal.owner {
            Owner::User { user_id } => user_id == me || may_link(goal.id),
            Owner::Team { .. } => false,
        })
        .collect()
}

/// What the user may do on `id`, as the server explains it (`V11`).
pub fn explanation(id: Uuid) -> Query<Explanation> {
    Query::new(format!("/access/items/{id}/explanation")).about(Topic::Item(id))
}

/// Whether these permissions let the user link objects to the goal (`D8`).
pub fn links(permissions: &[Permission]) -> bool {
    permissions.contains(&Permission::Link)
}

/// The people who may be given a step: the task's members (`G4`).
pub fn members(id: Uuid) -> Query<ItemMembers> {
    Query::new(format!("/items/{id}/members")).about(Topic::Item(id))
}

/// The task's members, the user first, then by name.
pub fn assignable(members: &[ItemMember], me: Uuid) -> Vec<&ItemMember> {
    let mut all: Vec<&ItemMember> = members.iter().collect();
    all.sort_by(|a, b| {
        (a.user_id != me).cmp(&(b.user_id != me)).then_with(|| {
            a.display_name
                .to_lowercase()
                .cmp(&b.display_name.to_lowercase())
        })
    });
    all
}

/// Done steps of all steps, for the detail's progress (`G3`).
pub fn progress(task: &TaskView) -> (usize, usize) {
    let done = task
        .subtasks
        .iter()
        .filter(|step| step.done_at.is_some())
        .count();
    (done, task.subtasks.len())
}

#[cfg(test)]
mod tests {
    use chrono::{DateTime, Utc};
    use proptest::prelude::*;

    use super::*;
    use crate::contracts::items::MemberRole;

    fn day(month: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, month, day).unwrap()
    }

    fn draft(title: &str, steps: &[&str]) -> Draft {
        Draft {
            title: title.into(),
            steps: steps.iter().map(|step| (*step).to_owned()).collect(),
            ..Draft::default()
        }
    }

    #[test]
    fn g2_a_task_needs_a_written_step() {
        assert_eq!(draft("Rapor", &[]).steps_problem(), Some(Problem::NoStep));
        assert_eq!(
            draft("Rapor", &["  ", ""]).steps_problem(),
            Some(Problem::NoStep)
        );
        assert_eq!(draft("Rapor", &["", "Taslak"]).steps_problem(), None);
        assert_eq!(
            draft("  ", &[]).first_problem(),
            Some((0, Problem::NoTitle)),
            "the first step comes first"
        );
        assert_eq!(
            draft("Rapor", &[" "]).first_problem(),
            Some((1, Problem::NoStep))
        );
    }

    #[test]
    fn the_request_has_only_what_is_written() {
        let mut written = draft(" Rapor ", &[" Taslak ", "", "Gönder"]);
        written.description = "  ".into();
        written.due = Some(day(12, 20));
        let request = written.request();
        assert_eq!(request.title, "Rapor");
        assert_eq!(request.description, None);
        assert_eq!(request.start_date, None);
        assert_eq!(request.due_date, Some(day(12, 20)));
        let titles: Vec<String> = request
            .subtasks
            .unwrap()
            .into_iter()
            .map(|step| step.title)
            .collect();
        assert_eq!(titles, ["Taslak", "Gönder"]);
    }

    #[test]
    fn a_task_cannot_end_before_it_starts() {
        assert_eq!(
            dates_problem(Some(day(12, 20)), Some(day(12, 19))),
            Some(Problem::DueBeforeStart)
        );
        assert_eq!(dates_problem(Some(day(12, 20)), Some(day(12, 20))), None);
        assert_eq!(dates_problem(None, Some(day(12, 1))), None);
        let mut late = draft("Rapor", &["Taslak"]);
        late.start = Some(day(12, 20));
        late.due = Some(day(12, 1));
        assert_eq!(late.first_problem(), Some((2, Problem::DueBeforeStart)));
    }

    #[test]
    fn rows_move_inside_the_list() {
        let mut rows = vec!["a", "b", "c"];
        assert!(move_row(&mut rows, 0, 1));
        assert_eq!(rows, ["b", "a", "c"]);
        assert!(move_row(&mut rows, 2, -2));
        assert_eq!(rows, ["c", "b", "a"]);
        assert!(!move_row(&mut rows, 0, -1));
        assert!(!move_row(&mut rows, 2, 1));
        assert!(!move_row(&mut rows, 5, -1));
        assert_eq!(rows, ["c", "b", "a"]);
    }

    proptest! {
        #[test]
        fn moving_keeps_every_row(len in 1usize..8, index in 0usize..8, by in -8i32..8) {
            let mut rows: Vec<usize> = (0..len).collect();
            let moved = move_row(&mut rows, index, by);
            let mut sorted = rows.clone();
            sorted.sort_unstable();
            prop_assert_eq!(sorted, (0..len).collect::<Vec<_>>());
            if moved {
                let to = usize::try_from(i64::try_from(index).unwrap() + i64::from(by)).unwrap();
                prop_assert_eq!(rows[to], index);
            } else {
                prop_assert_eq!(rows, (0..len).collect::<Vec<_>>());
            }
        }
    }

    #[test]
    fn the_quick_days_end_at_the_weekend() {
        // 2026-12-17 is a Thursday.
        assert_eq!(
            quick_due(day(12, 17)),
            [day(12, 17), day(12, 18), day(12, 19)]
        );
        // Friday: Saturday is tomorrow already.
        assert_eq!(quick_due(day(12, 18)), [day(12, 18), day(12, 19)]);
        // Monday.
        assert_eq!(
            quick_due(day(12, 14)),
            [day(12, 14), day(12, 15), day(12, 19)]
        );
        assert_eq!(quick_due(day(12, 20)).len(), 2, "Sunday");
    }

    fn view(start: Option<NaiveDate>, due: Option<NaiveDate>) -> TaskView {
        serde_json::from_value(serde_json::json!({
            "item": item(1, "task", Owner::User { user_id: Uuid::from_u128(9) }),
            "start_date": start, "due_date": due,
            "subtasks": [
                { "id": Uuid::from_u128(2), "task_id": Uuid::from_u128(1), "title": "Taslak",
                  "position": 0, "done_at": "2026-12-10T08:00:00Z", "done_by": null, "assignee_ids": [] },
                { "id": Uuid::from_u128(3), "task_id": Uuid::from_u128(1), "title": "Gönder",
                  "position": 1, "done_at": null, "done_by": null, "assignee_ids": [] }
            ],
            "tags": [], "pages": [], "member_ids": []
        }))
        .unwrap()
    }

    #[test]
    fn only_changed_dates_are_sent() {
        let task = view(Some(day(12, 1)), None);
        assert!(dates_patch(&task, Some(day(12, 1)), None).is_none());
        let patch = dates_patch(&task, Some(day(12, 1)), Some(day(12, 9))).unwrap();
        assert_eq!(patch.start_date, None, "not sent");
        assert_eq!(patch.due_date, Some(Some(day(12, 9))));
        let cleared = dates_patch(&task, None, None).unwrap();
        assert_eq!(cleared.start_date, Some(None), "taken away");
        assert_eq!(progress(&task), (1, 2));
    }

    fn item(id: u128, kind: &str, owner: Owner) -> Item {
        let at: DateTime<Utc> = "2026-12-01T00:00:00Z".parse().unwrap();
        serde_json::from_value(serde_json::json!({
            "id": Uuid::from_u128(id), "kind": kind, "title": format!("Hedef {id}"),
            "description": null, "owner": owner, "team_visibility": null,
            "created_by": Uuid::from_u128(9), "created_at": at, "updated_at": at,
            "last_touched_at": at, "archived_at": null, "deleted_at": null
        }))
        .unwrap()
    }

    #[test]
    fn d8_d12_only_goals_the_user_may_link_to_are_offered() {
        let me = Uuid::from_u128(9);
        let other = Uuid::from_u128(8);
        let goals = vec![
            item(1, "goal", Owner::User { user_id: me }),
            item(2, "goal", Owner::User { user_id: other }),
            item(3, "goal", Owner::User { user_id: other }),
            item(4, "goal", Owner::Team { team_id: other }),
            item(5, "task", Owner::User { user_id: me }),
        ];
        let offered: Vec<Uuid> = offered_goals(&goals, me, |id| id == Uuid::from_u128(3))
            .into_iter()
            .map(|goal| goal.id)
            .collect();
        assert_eq!(offered, [Uuid::from_u128(1), Uuid::from_u128(3)]);
        assert!(links(&[Permission::View, Permission::Link]));
        assert!(!links(&[Permission::View, Permission::Edit]));
    }

    #[test]
    fn g4_the_user_comes_first_among_the_assignable() {
        let me = Uuid::from_u128(9);
        let member = |id: u128, name: &str| ItemMember {
            user_id: Uuid::from_u128(id),
            display_name: name.into(),
            roles: vec![MemberRole::Assignee],
            via_goal: false,
        };
        let members = [member(1, "zeynep"), member(9, "ada"), member(2, "Ayşe")];
        let names: Vec<&str> = assignable(&members, me)
            .into_iter()
            .map(|member| member.display_name.as_str())
            .collect();
        assert_eq!(names, ["ada", "Ayşe", "zeynep"]);
    }
}
