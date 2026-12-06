import { Button, cx, Input, Text } from "@secondbrain/ui";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Pressable, View } from "react-native";

import { type Pickable, searchFriends, toggled } from "./model";

export interface FriendPickerProps<T extends Pickable> {
  /** Friends who can still be added; the caller leaves out members and invitees. */
  friends: readonly T[];
  loading?: boolean;
  /** Shown when there is nobody to pick. */
  emptyText: string;
  /** Names the action, e.g. "Davet et"; the count of chosen people is added to it. */
  confirmLabel: string;
  busy?: boolean;
  /** Runs once for everyone chosen. */
  onConfirm: (chosen: T[]) => void;
}

/** A searchable list of friends with a checkbox each; the caller keeps the choice (UX13). */
export function FriendChecklist<T extends Pickable>({
  friends,
  selected,
  onChange,
}: {
  friends: readonly T[];
  selected: readonly string[];
  onChange: (selected: string[]) => void;
}) {
  const { t } = useTranslation();
  const [query, setQuery] = useState("");
  const shown = searchFriends(friends, query);
  return (
    <View className="gap-2">
      <Input
        label={t("people.search")}
        value={query}
        onChangeText={setQuery}
        autoCapitalize="none"
      />
      {shown.length === 0 ? <Text tone="muted">{t("people.noMatch")}</Text> : null}
      {shown.map((friend) => {
        const checked = selected.includes(friend.user_id);
        return (
          <Pressable
            key={friend.user_id}
            accessibilityRole="checkbox"
            accessibilityLabel={friend.display_name}
            aria-checked={checked}
            onPress={() => {
              onChange(toggled(selected, friend.user_id));
            }}
            className="min-h-10 flex-row items-center gap-2 rounded-md px-1 py-1.5 active:opacity-70"
          >
            <View
              className={cx(
                "h-5 w-5 items-center justify-center rounded-sm border",
                checked ? "border-primary bg-primary" : "border-border",
              )}
            >
              {checked ? <Text variant="caption">✓</Text> : null}
            </View>
            <Text className="flex-1" numberOfLines={1}>
              {friend.display_name}
            </Text>
          </Pressable>
        );
      })}
    </View>
  );
}

/**
 * Picks several friends at once (PRD UX13): a search over the friend list, a checkbox per friend
 * and one button for all of them. Rows are pressed; nothing depends on hover (ADR-0012).
 */
export function FriendPicker<T extends Pickable>({
  friends,
  loading = false,
  emptyText,
  confirmLabel,
  busy = false,
  onConfirm,
}: FriendPickerProps<T>) {
  const { t } = useTranslation();
  const [selected, setSelected] = useState<string[]>([]);
  // A friend who became a member meanwhile drops out of the choice.
  const chosen = friends.filter((friend) => selected.includes(friend.user_id));
  if (loading) return <Text tone="muted">{t("common.loading")}</Text>;
  if (friends.length === 0) return <Text tone="muted">{emptyText}</Text>;
  return (
    <View className="gap-2">
      <FriendChecklist friends={friends} selected={selected} onChange={setSelected} />
      <View className="self-start">
        <Button
          title={
            chosen.length === 0
              ? confirmLabel
              : t("people.confirmCount", { label: confirmLabel, count: chosen.length })
          }
          disabled={chosen.length === 0}
          loading={busy}
          onPress={() => {
            onConfirm(chosen);
          }}
        />
      </View>
    </View>
  );
}
