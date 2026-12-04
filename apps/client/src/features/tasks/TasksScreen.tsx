import { IconButton } from "@secondbrain/ui";
import { useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { View } from "react-native";

import { Screen } from "@/features/shell";
import { useOpenItem } from "@/lib/detail";

import { KanbanBoard } from "./KanbanBoard";
import { TaskFormSheet } from "./TaskFormSheet";

/**
 * The user's tasks on their kanban board, and the way to create one. G7 (T7.6.4): the list view
 * is gone; old `?view=list` links land here too.
 */
export function TasksScreen() {
  const { t } = useTranslation();
  const openItem = useOpenItem();
  const client = useQueryClient();
  const [creating, setCreating] = useState(false);
  return (
    <Screen title={t("nav.tasks")}>
      <View className="flex-row items-center gap-2">
        <IconButton
          icon="add"
          tone="primary"
          variant="labeled"
          label={t("tasks.new")}
          onPress={() => {
            setCreating(true);
          }}
        />
      </View>
      <KanbanBoard />
      <TaskFormSheet
        visible={creating}
        onClose={() => {
          setCreating(false);
        }}
        onCreated={(task) => {
          setCreating(false);
          void client.invalidateQueries({ queryKey: ["board"] });
          openItem("task", task.item.id);
        }}
      />
    </Screen>
  );
}
