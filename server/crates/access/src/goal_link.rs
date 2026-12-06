//! Who may link an item to a goal, and under which condition (PRD D8, D9, ADR-0029). A pure
//! rule over who can see each side; [`crate::PermissionService::goal_link`] loads the sides.

use std::collections::BTreeSet;

use kernel::FieldErrorCode;
use uuid::Uuid;

/// The goal's side of a link: its personal owner, its assignees and everyone who can view it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GoalSide {
    pub owner: Option<Uuid>,
    pub assignees: BTreeSet<Uuid>,
    pub viewers: BTreeSet<Uuid>,
    /// Owned by a team: team goals keep the team rules (V4), not D8.
    pub team: bool,
}

/// The item's side of a link: its personal owner and everyone who can view it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ItemSide {
    pub owner: Option<Uuid>,
    pub viewers: BTreeSet<Uuid>,
    pub team: bool,
}

/// The condition a link meets (D8).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GoalLinkRule {
    /// K1: the goal's owner links an item they own. The goal's members watch it through the goal.
    OwnItemOwnGoal,
    /// K2: the item's viewers are the goal's viewers; nobody gains access.
    SameMembers,
    /// K3: the goal's owner or an assignee links an item of their own nobody else sees. The
    /// goal's members watch it through the goal.
    OwnUnsharedItem,
    /// A team owns the goal or the item: the team rules apply (V4), not D8.
    Team,
}

impl GoalLinkRule {
    /// Whether the goal's members watch the item through the goal (D9).
    #[must_use]
    pub const fn shares_via_goal(self) -> bool {
        matches!(self, Self::OwnItemOwnGoal | Self::OwnUnsharedItem)
    }
}

/// Why a link is refused (D8, UX2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GoalLinkRefusal {
    /// Only the goal's owner and assignees link items to it.
    NotGoalManager,
    /// Someone who can see the item is not on the goal.
    OutsideGoal,
    /// The item is someone else's, or shared, and its members are not the goal's members: only
    /// its owner could open it to the rest of the goal.
    MembersDiffer,
}

impl GoalLinkRefusal {
    /// The field error code sent to the client, which shows its own text for it.
    #[must_use]
    pub const fn code(self) -> FieldErrorCode {
        match self {
            Self::NotGoalManager => FieldErrorCode::NotGoalManager,
            Self::OutsideGoal => FieldErrorCode::OutsideGoal,
            Self::MembersDiffer => FieldErrorCode::MembersDiffer,
        }
    }

    /// A developer-facing description.
    #[must_use]
    pub const fn message(self) -> &'static str {
        match self {
            Self::NotGoalManager => "only the goal's owner and assignees can link items to it",
            Self::OutsideGoal => "someone who can see the item is not on the goal",
            Self::MembersDiffer => "the item's members are not the goal's members",
        }
    }
}

/// Which condition `actor` linking `item` to `goal` meets, or why it is refused (D8). Linking
/// never gives anyone access to an item the actor does not own (ADR-0029).
///
/// # Errors
/// The refusal.
pub fn goal_link_rule(
    actor: Uuid,
    goal: &GoalSide,
    item: &ItemSide,
) -> Result<GoalLinkRule, GoalLinkRefusal> {
    if goal.team || item.team {
        return Ok(GoalLinkRule::Team);
    }
    let goal_owner = goal.owner == Some(actor);
    if !goal_owner && !goal.assignees.contains(&actor) {
        return Err(GoalLinkRefusal::NotGoalManager);
    }
    if !item.viewers.is_subset(&goal.viewers) {
        return Err(GoalLinkRefusal::OutsideGoal);
    }
    let item_owner = item.owner == Some(actor);
    if item_owner && goal_owner {
        Ok(GoalLinkRule::OwnItemOwnGoal)
    } else if item_owner && item.viewers.iter().all(|&user| user == actor) {
        Ok(GoalLinkRule::OwnUnsharedItem)
    } else if item.viewers == goal.viewers {
        Ok(GoalLinkRule::SameMembers)
    } else {
        Err(GoalLinkRefusal::MembersDiffer)
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    fn user(n: u8) -> Uuid {
        Uuid::from_u128(u128::from(n) + 1)
    }

    fn users(ns: &[u8]) -> BTreeSet<Uuid> {
        ns.iter().map(|&n| user(n)).collect()
    }

    fn goal(owner: u8, assignees: &[u8], watchers: &[u8]) -> GoalSide {
        let mut viewers = users(assignees);
        viewers.extend(users(watchers));
        viewers.insert(user(owner));
        GoalSide {
            owner: Some(user(owner)),
            assignees: users(assignees),
            viewers,
            team: false,
        }
    }

    fn item(owner: u8, others: &[u8]) -> ItemSide {
        let mut viewers = users(others);
        viewers.insert(user(owner));
        ItemSide {
            owner: Some(user(owner)),
            viewers,
            team: false,
        }
    }

    #[test]
    fn k1_the_goal_owner_links_an_item_of_their_own() {
        let g = goal(0, &[1], &[2]);
        assert_eq!(
            goal_link_rule(user(0), &g, &item(0, &[2])),
            Ok(GoalLinkRule::OwnItemOwnGoal)
        );
    }

    #[test]
    fn k2_an_item_with_the_goal_s_members_links_without_new_access() {
        let g = goal(0, &[1], &[]);
        // Ada's goal, Bob's shared task with the same two people: Bob (assignee) links it.
        assert_eq!(
            goal_link_rule(user(1), &g, &item(1, &[0])),
            Ok(GoalLinkRule::SameMembers)
        );
        // Ada links Bob's task too: same members, nobody gains access.
        assert_eq!(
            goal_link_rule(user(0), &g, &item(1, &[0])),
            Ok(GoalLinkRule::SameMembers)
        );
    }

    #[test]
    fn k3_an_assignee_links_an_unshared_item_of_their_own() {
        let g = goal(0, &[1], &[2]);
        assert_eq!(
            goal_link_rule(user(1), &g, &item(1, &[])),
            Ok(GoalLinkRule::OwnUnsharedItem)
        );
    }

    #[test]
    fn refusals() {
        let g = goal(0, &[1], &[2]);
        // A watcher of the goal cannot link.
        assert_eq!(
            goal_link_rule(user(2), &g, &item(2, &[])),
            Err(GoalLinkRefusal::NotGoalManager)
        );
        // Someone outside the goal sees the item.
        assert_eq!(
            goal_link_rule(user(0), &g, &item(0, &[3])),
            Err(GoalLinkRefusal::OutsideGoal)
        );
        // The assignee's own task, shared with the owner only: not unshared, not the same members.
        assert_eq!(
            goal_link_rule(user(1), &g, &item(1, &[0])),
            Err(GoalLinkRefusal::MembersDiffer)
        );
        // Someone else's item whose members are fewer than the goal's (the beta bug, GB-54).
        assert_eq!(
            goal_link_rule(user(0), &g, &item(1, &[0])),
            Err(GoalLinkRefusal::MembersDiffer)
        );
    }

    #[test]
    fn team_goals_and_items_keep_the_team_rules() {
        let mut g = goal(0, &[], &[]);
        g.team = true;
        assert_eq!(
            goal_link_rule(user(5), &g, &item(5, &[6])),
            Ok(GoalLinkRule::Team)
        );
        let mut i = item(5, &[]);
        i.team = true;
        assert_eq!(
            goal_link_rule(user(5), &goal(0, &[], &[]), &i),
            Ok(GoalLinkRule::Team)
        );
    }

    fn side() -> impl Strategy<Value = (u8, Vec<u8>, Vec<u8>)> {
        (
            0..5u8,
            prop::collection::vec(0..5u8, 0..4),
            prop::collection::vec(0..5u8, 0..4),
        )
    }

    proptest! {
        /// ADR-0029: a link that gives anyone new access is made only by the item's owner, and
        /// only by a manager of the goal; nobody outside the goal ever sees a linked item.
        #[test]
        fn linking_opens_access_only_to_the_owner_s_own_items(
            actor in 0..5u8,
            (g_owner, assignees, watchers) in side(),
            (i_owner, others, _) in side(),
        ) {
            let g = goal(g_owner, &assignees, &watchers);
            let i = item(i_owner, &others);
            let actor = user(actor);
            match goal_link_rule(actor, &g, &i) {
                Ok(rule) => {
                    prop_assert!(g.owner == Some(actor) || g.assignees.contains(&actor));
                    prop_assert!(i.viewers.is_subset(&g.viewers));
                    if rule.shares_via_goal() {
                        prop_assert_eq!(i.owner, Some(actor));
                    } else {
                        prop_assert_eq!(rule, GoalLinkRule::SameMembers);
                        prop_assert_eq!(&i.viewers, &g.viewers);
                    }
                }
                Err(GoalLinkRefusal::NotGoalManager) => {
                    prop_assert!(g.owner != Some(actor) && !g.assignees.contains(&actor));
                }
                Err(GoalLinkRefusal::OutsideGoal) => {
                    prop_assert!(!i.viewers.is_subset(&g.viewers));
                }
                Err(GoalLinkRefusal::MembersDiffer) => {
                    prop_assert!(i.viewers != g.viewers);
                }
            }
        }

        /// Every condition is honoured: a link meeting K1, K2 or K3 is never refused.
        #[test]
        fn a_link_meeting_a_condition_is_allowed(
            actor in 0..5u8,
            (g_owner, assignees, watchers) in side(),
            (i_owner, others, _) in side(),
        ) {
            let g = goal(g_owner, &assignees, &watchers);
            let i = item(i_owner, &others);
            let actor = user(actor);
            let manager = g.owner == Some(actor) || g.assignees.contains(&actor);
            let inside = i.viewers.is_subset(&g.viewers);
            let k1 = g.owner == Some(actor) && i.owner == Some(actor);
            let k2 = i.viewers == g.viewers;
            let k3 = i.owner == Some(actor) && i.viewers.len() == 1;
            prop_assert_eq!(
                goal_link_rule(actor, &g, &i).is_ok(),
                manager && inside && (k1 || k2 || k3)
            );
        }
    }
}
