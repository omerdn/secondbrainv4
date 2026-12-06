import type { NotificationKind, NotificationPayload } from "@secondbrain/api-types";
import type { TFunction } from "i18next";

import { formatAmount } from "@/lib/decimal";
import { itemPath, kindLabel } from "@/lib/items";

/** The one-line text of a notification, shared by the center and desktop notifications. */
export function notificationText(
  payload: NotificationPayload,
  t: TFunction,
  language: string,
): string {
  if (payload.type === "goal_access_request") {
    return payload.goal_title === undefined
      ? t("notifications.goalAccessRequest", {
          user: payload.user_name,
          title: payload.item_title,
        })
      : t("notifications.goalAccessRequestIn", {
          user: payload.user_name,
          title: payload.item_title,
          goal: payload.goal_title,
        });
  }
  if (payload.type === "goal_access_declined") {
    return t("notifications.goalAccessDeclined", {
      owner: payload.owner_name,
      user: payload.user_name,
      title: payload.item_title,
    });
  }
  return payload.type === "invitation"
    ? t("notifications.invitation", {
        from: payload.from_name,
        title: payload.item_title,
        kind: t(`items.kinds.${kindLabel(payload.item_kind)}`).toLocaleLowerCase(language),
      })
    : payload.type === "nudge"
      ? t("notifications.nudge", { from: payload.from_name })
      : payload.type === "reaction"
        ? t(
            payload.activity_kind === "recorded"
              ? "notifications.reactionEntry"
              : "notifications.reaction",
            {
              from: payload.from_name,
              emoji: payload.emoji,
              title: payload.item_title,
            },
          )
        : payload.type === "assignment"
          ? payload.subtask_title
            ? t("notifications.assignmentSubtask", {
                from: payload.from_name,
                title: payload.item_title,
                subtask: payload.subtask_title,
              })
            : t("notifications.assignment", {
                from: payload.from_name,
                title: payload.item_title,
              })
          : payload.type === "sharing_change"
            ? payload.change === "removed"
              ? t("notifications.sharingRemoved", {
                  from: payload.from_name,
                  title: payload.item_title,
                })
              : t("notifications.sharingOwner", { title: payload.item_title })
            : payload.type === "forgotten_reminder"
              ? t("notifications.forgotten", {
                  count: payload.count,
                  titles: payload.titles.join(", "),
                })
              : payload.type === "invitation_declined"
                ? t("notifications.invitationDeclined", {
                    from: payload.from_name,
                    title: payload.item_title,
                  })
                : payload.type === "session_invitation"
                  ? t("notifications.sessionInvitation", { from: payload.from_name })
                  : payload.type === "team_invitation_declined"
                    ? t("notifications.teamInvitationDeclined", {
                        from: payload.from_name,
                        team: payload.team_name,
                      })
                    : payload.type === "team_invitation"
                      ? t("notifications.teamInvitation", {
                          from: payload.from_name,
                          team: payload.team_name,
                          role: t(`notifications.teamRoles.${payload.role}`),
                        })
                      : payload.type === "weekly_summary"
                        ? t("notifications.weeklySummary", {
                            from: shortDate(payload.week_start, language),
                            to: shortDate(payload.week_end, language),
                          })
                        : payload.type === "subscription_reminder"
                          ? t("notifications.subscriptionReminder", {
                              title: payload.title,
                              amount: `${formatAmount(payload.amount, language)} TL`,
                              date: shortDate(payload.renewal_date, language),
                            })
                          : t("notifications.routineReminder", {
                              title: payload.title,
                              time: payload.time,
                            });
}

/** The screen a notification opens (BL1), or `null` when it opens none. */
export function notificationPath(payload: NotificationPayload): string | null {
  switch (payload.type) {
    case "routine_reminder":
      return itemPath("routine", payload.routine_id);
    case "reaction":
    case "assignment":
    case "invitation_declined":
    case "goal_access_declined":
      return itemPath(payload.item_kind, payload.item_id);
    case "forgotten_reminder":
      return "/";
    case "subscription_reminder":
      return "/budget";
    case "team_invitation_declined":
      return `/teams/${payload.team_id}`;
    case "session_invitation":
      return "/session";
    case "sharing_change":
      return payload.item_id === null ? null : `/items/${payload.item_id}`;
    default:
      return null;
  }
}

/** The preference type (BL3) a notification belongs to. */
export function notificationKind(payload: NotificationPayload): NotificationKind {
  switch (payload.type) {
    case "team_invitation":
    case "invitation_declined":
    case "team_invitation_declined":
    case "session_invitation":
    case "goal_access_request":
    case "goal_access_declined":
      return "invitation";
    default:
      return payload.type;
  }
}

/** Short localized date, e.g. "1 Ara". */
export function shortDate(date: string, locale: string): string {
  const [y, m, d] = date.split("-").map(Number);
  return new Date(y ?? 1970, (m ?? 1) - 1, d ?? 1).toLocaleDateString(locale, {
    day: "numeric",
    month: "short",
  });
}
