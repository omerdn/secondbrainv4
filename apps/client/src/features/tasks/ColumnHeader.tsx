import type { BoardColumn, UpdateBoardColumnRequest } from "@secondbrain/api-types";
import { Button, IconButton, Input, Text, themes, useScheme } from "@secondbrain/ui";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Pressable, View } from "react-native";

import { TAG_COLORS } from "@/lib/tags";

/** Colors offered for a column (G6a): the tag palette, so the app keeps one set of colors. */
export const COLUMN_COLORS = TAG_COLORS;

export interface ColumnHeaderProps {
  column: BoardColumn;
  /** What the column is called on screen (the inbox has a translated name). */
  title: string;
  /** The column to land after when moved one step left or right; null when it cannot move. */
  left: string | null;
  right: string | null;
  busy: boolean;
  onUpdate: (body: UpdateBoardColumnRequest) => void;
  onDelete: () => void;
}

/**
 * A kanban column's header (PRD G6a, ADR-0012): the name, which turns into a field when pressed,
 * and always-visible controls (color, move left and right, delete). The inbox can only be colored:
 * it stays first and cannot be renamed or deleted. Deleting asks first; the cards go to the inbox.
 */
export function ColumnHeader({
  column,
  title,
  left,
  right,
  busy,
  onUpdate,
  onDelete,
}: ColumnHeaderProps) {
  const { t } = useTranslation();
  const c = themes[useScheme()];
  const [renaming, setRenaming] = useState(false);
  const [name, setName] = useState(column.name);
  const [coloring, setColoring] = useState(false);
  const [confirming, setConfirming] = useState(false);

  const save = () => {
    const trimmed = name.trim();
    setRenaming(false);
    if (trimmed !== "" && trimmed !== column.name) onUpdate({ name: trimmed });
    else setName(column.name);
  };

  return (
    <View className="gap-2">
      <View className="min-h-8 flex-row items-center gap-2">
        {renaming ? (
          <View className="flex-1">
            <Input
              label={t("board.columnName")}
              value={name}
              maxLength={60}
              autoFocus
              selectTextOnFocus
              onChangeText={setName}
              onSubmitEditing={save}
              onBlur={save}
              onKeyPress={(event) => {
                if (event.nativeEvent.key === "Escape") {
                  setName(column.name);
                  setRenaming(false);
                }
              }}
            />
          </View>
        ) : (
          <Pressable
            className="flex-1 flex-row items-center gap-2"
            accessibilityRole={column.is_inbox ? undefined : "button"}
            accessibilityLabel={
              column.is_inbox ? undefined : t("board.renameNamed", { name: column.name })
            }
            disabled={column.is_inbox || busy}
            onPress={() => {
              setName(column.name);
              setRenaming(true);
            }}
          >
            <View
              style={{
                width: 8,
                height: 8,
                borderRadius: 4,
                backgroundColor: column.color ?? c["ink-inactive"],
              }}
              importantForAccessibility="no"
              aria-hidden
            />
            <Text
              accessibilityRole="header"
              accessibilityLabel={`${title} (${String(column.cards.length)})`}
              weight={700}
              numberOfLines={1}
              style={{ fontSize: 15, lineHeight: 22, flexShrink: 1 }}
            >
              {title}
            </Text>
            <Text variant="meta" weight={600} tone="muted" numeric aria-hidden>
              {String(column.cards.length)}
            </Text>
          </Pressable>
        )}
        <IconButton
          icon="color"
          size="sm"
          tone="muted"
          label={t("board.colorOf", { name: title })}
          accessibilityState={{ expanded: coloring }}
          disabled={busy}
          onPress={() => {
            setColoring((open) => !open);
            setConfirming(false);
          }}
        />
        {column.is_inbox ? null : (
          <>
            <IconButton
              icon="moveLeft"
              size="sm"
              tone="muted"
              label={t("board.moveLeftNamed", { name: title })}
              disabled={busy || left === null}
              onPress={() => {
                if (left !== null) onUpdate({ after_column_id: left });
              }}
            />
            <IconButton
              icon="moveRight"
              size="sm"
              tone="muted"
              label={t("board.moveRightNamed", { name: title })}
              disabled={busy || right === null}
              onPress={() => {
                if (right !== null) onUpdate({ after_column_id: right });
              }}
            />
            <IconButton
              icon="delete"
              size="sm"
              tone="muted"
              label={t("board.deleteNamed", { name: title })}
              disabled={busy}
              onPress={() => {
                setConfirming(true);
                setColoring(false);
              }}
            />
          </>
        )}
      </View>
      {coloring ? (
        <View
          className="flex-row flex-wrap gap-2"
          accessibilityRole="radiogroup"
          accessibilityLabel={t("board.colorOf", { name: title })}
        >
          {COLUMN_COLORS.map((color) => (
            <Pressable
              key={color}
              accessibilityRole="radio"
              accessibilityLabel={color}
              accessibilityState={{ checked: column.color === color }}
              className={
                column.color === color
                  ? "h-7 w-7 rounded-full border-2 border-text"
                  : "h-7 w-7 rounded-full border-2 border-transparent"
              }
              style={{ backgroundColor: color }}
              disabled={busy}
              onPress={() => {
                setColoring(false);
                if (column.color !== color) onUpdate({ color });
              }}
            />
          ))}
          <Button
            title={t("board.noColor")}
            variant="ghost"
            size="sm"
            disabled={busy || column.color === null}
            onPress={() => {
              setColoring(false);
              onUpdate({ color: "" });
            }}
          />
        </View>
      ) : null}
      {confirming ? (
        <View className="gap-2 rounded-md border border-border p-2" accessibilityRole="alert">
          <Text variant="caption">{t("board.deleteConfirm", { name: title })}</Text>
          <View className="flex-row justify-end gap-2">
            <Button
              title={t("tasks.cancel")}
              variant="ghost"
              size="sm"
              onPress={() => {
                setConfirming(false);
              }}
            />
            <Button
              title={t("board.deleteColumn")}
              variant="danger"
              size="sm"
              disabled={busy}
              onPress={() => {
                setConfirming(false);
                onDelete();
              }}
            />
          </View>
        </View>
      ) : null}
    </View>
  );
}
