import { DetailModal } from "@secondbrain/ui";
import { useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";

import { GoalDetailScreen } from "@/features/goals";
import { ItemActions, ItemDetailScreen } from "@/features/items";
import { RoutineDetailScreen } from "@/features/routines";
import { type ScreenFrame, ScreenFrameContext } from "@/features/shell";
import { TaskDetailScreen } from "@/features/tasks";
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
 * The one detail modal of the shell (PRD UX3, ADR-0028). It follows `?detail=` in the address:
 * set, the item opens over whatever screen is showing; removed (close, Esc, back), it closes.
 * The detail screens are reused as they are; inside the modal their `Screen` is just a body.
 */
export function DetailHost() {
  const { t } = useTranslation();
  const { current, close } = useDetail();
  const [title, setTitle] = useState("");
  const [item, setItem] = useState<string | null>(null);
  const frame = useMemo<ScreenFrame>(() => ({ mode: "modal", setTitle, setItem }), []);
  useEffect(() => {
    if (current === null) {
      resetDetailHistory();
      setTitle("");
      setItem(null);
    }
  }, [current]);
  return (
    <DetailModal
      visible={current !== null}
      onClose={close}
      title={title}
      closeLabel={t("tags.close")}
      actions={item === null ? undefined : <ItemActions key={item} id={item} />}
    >
      {current === null ? null : (
        <ScreenFrameContext.Provider value={frame}>
          <DetailBody target={current} />
        </ScreenFrameContext.Provider>
      )}
    </DetailModal>
  );
}
