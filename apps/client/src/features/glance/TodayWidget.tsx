import { FlexWidget, TextWidget } from "react-native-android-widget";

import type { Glance } from "./model";

/** What the widget says; translated by the caller (the widget renders outside React's tree). */
export interface WidgetTexts {
  title: string;
  routines: string;
  empty: string;
  more: string | null;
  signedOut: string | null;
}

const SCHEME = "secondbrain";

/** The Android home screen widget (T7.3.2): today's routines and due tasks. */
export function TodayWidget({ glance, texts }: { glance: Glance | null; texts: WidgetTexts }) {
  return (
    <FlexWidget
      clickAction="OPEN_APP"
      accessibilityLabel={texts.title}
      style={{
        height: "match_parent",
        width: "match_parent",
        flexDirection: "column",
        padding: 14,
        borderRadius: 20,
        backgroundColor: "#1E1B4B",
      }}
    >
      <TextWidget
        text={texts.title}
        style={{ fontSize: 16, fontWeight: "700", color: "#FFFFFF" }}
      />
      {texts.signedOut !== null || glance === null ? (
        <TextWidget
          text={texts.signedOut ?? texts.empty}
          style={{ fontSize: 13, color: "#C7D2FE", marginTop: 6 }}
        />
      ) : (
        <FlexWidget style={{ flexDirection: "column", marginTop: 6, width: "match_parent" }}>
          <TextWidget text={texts.routines} style={{ fontSize: 13, color: "#C7D2FE" }} />
          {glance.tasks.length === 0 ? (
            <TextWidget
              text={texts.empty}
              style={{ fontSize: 13, color: "#E0E7FF", marginTop: 6 }}
            />
          ) : (
            glance.tasks.map((task) => (
              <FlexWidget
                key={task.id}
                clickAction="OPEN_URI"
                clickActionData={{ uri: `${SCHEME}:/${task.path}` }}
                style={{ marginTop: 6, width: "match_parent" }}
              >
                <TextWidget
                  text={`${task.overdue ? "! " : "• "}${task.title}`}
                  maxLines={1}
                  truncate="END"
                  style={{
                    width: "match_parent",
                    fontSize: 14,
                    color: task.overdue ? "#FCA5A5" : "#FFFFFF",
                  }}
                />
              </FlexWidget>
            ))
          )}
          {texts.more === null ? null : (
            <TextWidget
              text={texts.more}
              style={{ fontSize: 12, color: "#A5B4FC", marginTop: 4 }}
            />
          )}
        </FlexWidget>
      )}
    </FlexWidget>
  );
}
