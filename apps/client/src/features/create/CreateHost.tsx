import { useQueryClient } from "@tanstack/react-query";

import { GoalFormSheet } from "@/features/goals";
import { RoutineFormSheet } from "@/features/routines";
import { TaskFormSheet } from "@/features/tasks";
import { useOpenItem } from "@/lib/detail";

import type { CreateKind } from "./kinds";

/**
 * The creation windows "Yeni ekle" opens from anywhere (PRD UX6): the same forms the section
 * screens use. A created item opens in its detail, as from its own screen.
 */
export function CreateHost({
  kind,
  title,
  onClose,
}: {
  kind: CreateKind | null;
  /** A task's title from the quick add (PRD H7). */
  title?: string;
  onClose: () => void;
}) {
  const client = useQueryClient();
  const openItem = useOpenItem();
  return (
    <>
      <TaskFormSheet
        visible={kind === "task"}
        {...(title === undefined ? {} : { initialTitle: title })}
        onClose={onClose}
        onCreated={(task) => {
          onClose();
          void client.invalidateQueries({ queryKey: ["board"] });
          openItem("task", task.item.id);
        }}
      />
      <RoutineFormSheet
        visible={kind === "routine"}
        onClose={onClose}
        onCreated={(routine) => {
          onClose();
          openItem("routine", routine.item.id);
        }}
      />
      <GoalFormSheet
        visible={kind === "goal"}
        onClose={onClose}
        onCreated={(goal) => {
          onClose();
          openItem("goal", goal.item.id);
        }}
      />
    </>
  );
}
