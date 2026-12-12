import { Drawer, Icon, Text } from "@secondbrain/ui";
import { useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { View } from "react-native";

import { GoalDetailScreen } from "@/features/goals";
import { ItemActions, ItemDetailScreen } from "@/features/items";
import { RoutineDetailScreen } from "@/features/routines";
import { type ScreenFrame, ScreenFrameContext } from "@/features/shell";
import { TaskDetailActions, TaskDetailScreen } from "@/features/tasks";
import { TrackerDetailScreen } from "@/features/trackers";
import { type DetailTarget, resetDetailHistory, useDetail } from "@/lib/detail";

function DetailBody({ target }: { target: DetailTarget }) {
  switch (target.kind) {
    case "task":
      return <TaskDetailScreen key={target.id} id={target.id} />;
    case "routine":
      return <RoutineDetailScreen key={target.id} id={target.id} />;
    case "goal":
      return <GoalDetailScreen key={target.id} id={target.id} />;
    case "tracker":
      return <TrackerDetailScreen key={target.id} id={target.id} />;
    default:
      return <ItemDetailScreen key={target.id} id={target.id} />;
  }
}

/**
 * The one detail panel of the shell (PRD UX3, ADR-0028, ADR-0031): from the right on wide
 * screens, the whole screen on narrow ones. It follows `?detail=` in the address:
 * set, the item opens over whatever screen is showing; removed (close, Esc, back), it closes.
 * The detail screens are reused as they are; inside the panel their `Screen` is just a body.
 */
export function DetailHost() {
  const { t } = useTranslation();
  const { current, close } = useDetail();
  const [title, setTitle] = useState("");
  const [item, setItem] = useState<string | null>(null);
  const frame = useMemo<ScreenFrame>(() => ({ mode: "modal", setTitle, setItem }), []);
  // A module item (kind "item") only learns its kind when it loads; its header stays plain.
  const known = current === null || current.kind === "item" ? null : current.kind;
  useEffect(() => {
    if (current === null) {
      resetDetailHistory();
      setTitle("");
      setItem(null);
    }
  }, [current]);
  return (
    <Drawer
      visible={current !== null}
      onClose={close}
      title={title}
      closeLabel={t("tags.close")}
      header={
        current === null ? null : (
          <>
            {known === null ? null : (
              <>
                <Icon icon={known} size={18} tone="muted" />
                <Text variant="small" tone="muted" className="flex-1">
                  {t(`items.kinds.${known}`)}
                </Text>
              </>
            )}
            <View className="ml-auto">
              {item === null ? null : <ItemActions key={item} id={item} />}
            </View>
          </>
        )
      }
      {...(current?.kind === "task" && item !== null
        ? { footer: <TaskDetailActions key={item} id={item} onTrashed={close} /> }
        : {})}
    >
      {current === null ? null : (
        <View style={{ gap: 20 }}>
          <Text variant="page" accessibilityRole="header" style={{ fontSize: 28, lineHeight: 34 }}>
            {title}
          </Text>
          <ScreenFrameContext.Provider value={frame}>
            <DetailBody target={current} />
          </ScreenFrameContext.Provider>
        </View>
      )}
    </Drawer>
  );
}
