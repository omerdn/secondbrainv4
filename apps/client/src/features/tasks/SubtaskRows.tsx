import { fontFor, IconButton, InlineWarning, themes, useScheme } from "@secondbrain/ui";
import { type ComponentRef, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { TextInput, View } from "react-native";

/**
 * The subtasks of a task being made (PRD G2), one line each (design "Yeni görev"): Enter goes to
 * the next line and adds one at the end, so a list is typed without leaving the keyboard.
 */
export function SubtaskRows({
  rows,
  onChange,
  missing,
  autoFocus = false,
}: {
  rows: readonly string[];
  onChange: (rows: string[]) => void;
  /** G2, UX2: there must be at least one. */
  missing: boolean;
  /** Puts the cursor in the last line as the step opens. */
  autoFocus?: boolean;
}) {
  const { t } = useTranslation();
  const c = themes[useScheme()];
  const inputs = useRef<(ComponentRef<typeof TextInput> | null)[]>([]);
  // The line Enter just added takes the focus as it mounts.
  const focusNext = useRef<number | null>(autoFocus ? rows.length - 1 : null);
  const [focused, setFocused] = useState<number | null>(null);
  const add = () => {
    focusNext.current = rows.length;
    onChange([...rows, ""]);
  };
  const next = (index: number) => {
    if (index < rows.length - 1) {
      inputs.current[index + 1]?.focus();
    } else if ((rows[index] ?? "").trim() !== "") {
      add();
    }
  };
  return (
    <View style={{ gap: 4 }}>
      {rows.map((title, index) => (
        <View
          key={index}
          className="flex-row items-center"
          style={{
            gap: 12,
            borderBottomWidth: 1,
            borderBottomColor: focused === index ? c.primary : c.divider,
          }}
        >
          <View
            aria-hidden
            style={{
              width: 18,
              height: 18,
              borderRadius: 9,
              borderWidth: 2,
              borderColor: c["border-strong"],
            }}
          />
          <TextInput
            ref={(node) => {
              inputs.current[index] = node;
              if (node !== null && focusNext.current === index) {
                focusNext.current = null;
                node.focus();
              }
            }}
            accessibilityLabel={t("tasks.subtaskNumber", { number: index + 1 })}
            placeholder={t("tasks.subtaskPlaceholder")}
            placeholderTextColor={c["ink-subtle"]}
            value={title}
            maxLength={500}
            submitBehavior="submit"
            returnKeyType="next"
            onFocus={() => {
              setFocused(index);
            }}
            onBlur={() => {
              setFocused((current) => (current === index ? null : current));
            }}
            onSubmitEditing={() => {
              next(index);
            }}
            onChangeText={(value) => {
              onChange(rows.map((row, at) => (at === index ? value : row)));
            }}
            style={[
              {
                flex: 1,
                minWidth: 0,
                height: 44,
                fontFamily: fontFor("body", 500),
                fontSize: 15,
                color: c.ink,
              },
              // The line under the row draws focus.
              { outlineStyle: "none" } as object,
            ]}
          />
          <IconButton
            icon="delete"
            tone="danger"
            label={t("tasks.remove")}
            accessibilityLabel={t("tasks.removeNumber", { number: index + 1 })}
            onPress={() => {
              onChange(rows.filter((_, at) => at !== index));
            }}
          />
        </View>
      ))}
      <View className="self-start">
        <IconButton icon="add" tone="primary" label={t("tasks.addSubtask")} onPress={add} />
      </View>
      <InlineWarning visible={missing} message={t("tasks.subtasksRequired")} />
    </View>
  );
}
