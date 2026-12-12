import { useApi } from "@secondbrain/api-client/react";
import type { SearchHit } from "@secondbrain/api-types";
import {
  fontFor,
  Icon,
  IconButton,
  type IconMeaning,
  StatePressable,
  TagChip,
  Text,
  themes,
  ThemeScope,
  useEffects,
  useScheme,
} from "@secondbrain/ui";
import { useQuery } from "@tanstack/react-query";
import { type ReactNode, useEffect, useId, useState } from "react";
import { useTranslation } from "react-i18next";
import {
  Modal,
  Platform,
  Pressable,
  ScrollView,
  StyleSheet,
  TextInput,
  useWindowDimensions,
  View,
} from "react-native";
import { useSafeAreaInsets } from "react-native-safe-area-context";

import { useOpenItem } from "@/lib/detail";
import { kindLabel } from "@/lib/items";
import { isTauri } from "@/lib/platform";
import { step } from "@/lib/shortcuts";
import { suggestTags, useTagFilter } from "@/lib/tag-filter";
import { personalColor, useTagColors } from "@/lib/tags";

import { type Command, matchCommands, parseQuery, splitMatch } from "./commands";
import { openInNewTab, reveal } from "./dom";

/** How long typing pauses before a search goes out. */
export const SEARCH_DEBOUNCE_MS = 250;
/** Design: 640 wide, 120 from the top; below this width it fills the screen. */
const WIDTH = 640;
const FLOATING_FROM = 720;

const tiles = {
  task: ["type-gorev-soft", "type-gorev"],
  routine: ["type-rutin-soft", "type-rutin"],
  goal: ["type-hedef-soft", "type-hedef"],
  page: ["type-not-soft", "type-not"],
  notebook: ["type-not-soft", "type-not"],
  tracker: ["primary-soft", "primary-ink"],
} as const;
type Tile = keyof typeof tiles;

type Option =
  { type: "hit"; id: string; hit: SearchHit } | { type: "command"; id: string; command: Command };

/**
 * The command palette (design "Komut paleti"; PRD AR1, T7.8.16): finds items by title,
 * description, the caller's tags and page contents, and runs commands. `>` leaves only commands,
 * `#` only tags: those set the app-wide tag filter (E6) and do not search. The text field keeps
 * the focus while the arrows move through the list (the ARIA combobox pattern).
 */
export function CommandPalette({
  visible,
  onClose,
  commands,
}: {
  visible: boolean;
  onClose: () => void;
  commands: readonly Command[];
}) {
  const { t, i18n } = useTranslation();
  const locale = i18n.language;
  const api = useApi();
  const openItem = useOpenItem();
  const c = themes[useScheme()];
  const fx = useEffects();
  const window = useWindowDimensions();
  const insets = useSafeAreaInsets();
  const floating = window.width >= FLOATING_FROM;
  const listId = useId();
  const [text, setText] = useState("");
  const [query, setQuery] = useState("");
  const [active, setActive] = useState<string | null>(null);
  const filter = useTagFilter();
  const tags = useQuery({ queryKey: ["tags"], queryFn: api.tags.list, enabled: visible });
  const colorOf = useTagColors(tags.data);
  const suggestions = suggestTags(tags.data ?? [], text, filter.selected);
  const chosen = (tags.data ?? []).filter((tag) => filter.selected.includes(tag.id));
  const { mode, term } = parseQuery(text);
  const wanted = mode === "all" ? term : "";
  useEffect(() => {
    const id = setTimeout(() => {
      setQuery(wanted);
    }, SEARCH_DEBOUNCE_MS);
    return () => {
      clearTimeout(id);
    };
  }, [wanted]);
  const results = useQuery({
    queryKey: ["search", query],
    enabled: visible && query !== "" && wanted !== "",
    queryFn: () => api.search.query(query),
  });
  // Results of the previous word are not shown under the new one.
  const settled = wanted !== "" && query === wanted;
  const searching = wanted !== "" && (!settled || results.isPending);
  const hits = settled ? (results.data ?? []) : [];
  const found = matchCommands(commands, text, locale);
  const options: Option[] = [
    ...hits.map((hit) => ({ type: "hit" as const, id: `hit-${hit.item.id}`, hit })),
    ...found.map((command) => ({ type: "command" as const, id: `cmd-${command.id}`, command })),
  ];
  const at = options.findIndex((option) => option.id === active);
  // Until the results are in, Enter must not run the command that happens to be first.
  const current = at >= 0 ? options[at] : searching ? undefined : options[0];
  const domId = (option: Option) => `${listId}-${option.id}`;

  const close = () => {
    setText("");
    setQuery("");
    setActive(null);
    onClose();
  };
  const choose = (option: Option, newTab = false) => {
    if (option.type === "hit") {
      const { kind, id } = option.hit.item;
      if (newTab && openInNewTab(kind, id)) return;
      close();
      openItem(kind, id);
      return;
    }
    close();
    option.command.run();
  };
  const move = (by: 1 | -1) => {
    const from = current === undefined ? -1 : options.indexOf(current);
    const next = options[step(options.length, from, by)];
    if (next === undefined) return;
    setActive(next.id);
    reveal(domId(next));
  };
  const optionRow = (option: Option) => {
    const label =
      option.type === "hit"
        ? `${t(`items.kinds.${kindLabel(option.hit.item.kind)}`)}: ${option.hit.item.title}`
        : option.command.label;
    const selected = option === current;
    return (
      <StatePressable
        key={option.id}
        id={domId(option)}
        role="option"
        accessibilityLabel={label}
        aria-selected={selected}
        // The text field keeps the focus; the arrows reach every row.
        focusable={false}
        tabIndex={-1}
        onPress={() => {
          choose(option);
        }}
        className="flex-row items-center"
        style={({ hovered }) => ({
          minHeight: 48,
          gap: 12,
          paddingHorizontal: 12,
          paddingVertical: 6,
          borderRadius: 12,
          backgroundColor: selected ? c["primary-soft"] : hovered ? c["surface-hover"] : undefined,
        })}
      >
        {option.type === "hit" ? (
          <HitBody hit={option.hit} term={term} selected={selected} />
        ) : (
          <>
            <RowTile icon={option.command.icon} />
            <Text className="flex-1">{option.command.label}</Text>
            {Platform.OS === "web" && option.command.keys !== undefined ? (
              <Keys text={option.command.keys} />
            ) : null}
          </>
        )}
      </StatePressable>
    );
  };
  const notice =
    mode === "tags"
      ? suggestions.matches.length === 0
        ? t("search.noTags")
        : null
      : searching
        ? results.isError
          ? t("search.failed")
          : t("common.loading")
        : settled && results.isError
          ? t("search.failed")
          : settled && hits.length === 0
            ? t("search.none", { query })
            : term === ""
              ? mode === "commands"
                ? null
                : t("search.hint")
              : mode === "commands" && found.length === 0
                ? t("palette.noCommands")
                : null;

  return (
    <Modal visible={visible} transparent animationType="none" onRequestClose={close}>
      <ThemeScope>
        <Pressable
          testID="palette-backdrop"
          accessibilityRole="button"
          accessibilityLabel={t("tags.close")}
          onPress={close}
          style={[StyleSheet.absoluteFill, { backgroundColor: fx.overlay }]}
        />
        <View
          pointerEvents="box-none"
          style={{ flex: 1, alignItems: "center", paddingTop: floating ? 120 : 0 }}
        >
          <View
            role="dialog"
            aria-modal
            accessibilityViewIsModal
            aria-label={t("palette.title")}
            style={{
              width: floating ? WIDTH : "100%",
              flex: floating ? undefined : 1,
              maxHeight: floating ? window.height - 120 - 40 : undefined,
              paddingTop: floating ? 0 : insets.top,
              backgroundColor: c.surface,
              borderRadius: floating ? 20 : 0,
              boxShadow: fx.shadowModal,
              overflow: "hidden",
            }}
          >
            <View
              className="flex-row items-center"
              style={{
                height: 64,
                gap: 12,
                paddingLeft: 20,
                paddingRight: 12,
                borderBottomWidth: 1,
                borderBottomColor: c.divider,
              }}
            >
              <Icon icon="search" size={20} strokeWidth={2} color={c["ink-subtle"]} />
              <TextInput
                role="combobox"
                accessibilityLabel={t("search.label")}
                aria-expanded={options.length > 0}
                // React Native has no types for these two; react-native-web passes them on.
                {...({
                  "aria-controls": listId,
                  "aria-autocomplete": "list",
                  "aria-activedescendant": current === undefined ? undefined : domId(current),
                } as object)}
                placeholder={t("palette.placeholder")}
                placeholderTextColor={c["ink-subtle"]}
                value={text}
                onChangeText={(next) => {
                  setText(next);
                  setActive(null);
                }}
                autoFocus
                autoCapitalize="none"
                autoCorrect={false}
                maxLength={100}
                returnKeyType="search"
                submitBehavior="submit"
                onKeyPress={(event) => {
                  const { key } = event.nativeEvent;
                  if (key === "ArrowDown" || key === "ArrowUp") {
                    event.preventDefault();
                    move(key === "ArrowDown" ? 1 : -1);
                    return;
                  }
                  const keys = event.nativeEvent as { metaKey?: boolean; ctrlKey?: boolean };
                  if (key === "Enter" && (keys.metaKey === true || keys.ctrlKey === true)) {
                    event.preventDefault();
                    if (current !== undefined) choose(current, true);
                  }
                }}
                onSubmitEditing={() => {
                  if (current !== undefined) choose(current);
                }}
                style={[
                  {
                    flex: 1,
                    minWidth: 0,
                    height: 44,
                    fontFamily: fontFor("body", 400),
                    fontSize: 18,
                    color: c.ink,
                  },
                  // The only field of the window; its caret shows the focus.
                  { outlineStyle: "none" } as object,
                ]}
              />
              <IconButton icon="close" label={t("tags.close")} onPress={close} />
            </View>
            <ScrollView
              testID="palette-body"
              style={{ flexShrink: 1 }}
              contentContainerStyle={{
                padding: 8,
                paddingBottom: floating ? 8 : insets.bottom + 8,
              }}
              keyboardShouldPersistTaps="handled"
            >
              {chosen.length > 0 ? (
                <Section title={t("search.chosenTags")}>
                  <View className="flex-row flex-wrap gap-2 px-3 pb-2">
                    {chosen.map((tag) => (
                      <TagChip
                        key={tag.id}
                        label={tag.name}
                        teamColor={colorOf(tag)}
                        color={personalColor(tag)}
                        selected
                        accessibilityLabel={t("search.removeTag", { name: tag.name })}
                        onPress={() => {
                          filter.toggle(tag.id);
                        }}
                      />
                    ))}
                  </View>
                </Section>
              ) : null}
              {mode !== "commands" && suggestions.matches.length > 0 ? (
                <Section title={t("search.tags")}>
                  <View className="flex-row flex-wrap gap-2 px-3 pb-2">
                    {suggestions.matches.map((tag) => (
                      <TagChip
                        key={tag.id}
                        label={tag.name}
                        teamColor={colorOf(tag)}
                        color={personalColor(tag)}
                        selected={false}
                        accessibilityLabel={t("search.addTag", { name: tag.name })}
                        onPress={() => {
                          filter.toggle(tag.id);
                        }}
                      />
                    ))}
                  </View>
                </Section>
              ) : null}
              {notice === null ? null : (
                <Text
                  variant="small"
                  tone="muted"
                  accessibilityLiveRegion="polite"
                  style={{ paddingHorizontal: 12, paddingVertical: 10 }}
                >
                  {notice}
                </Text>
              )}
              <View
                id={listId}
                aria-label={t("palette.title")}
                // "listbox" is a valid ARIA role that React Native's `Role` type lacks.
                {...({ role: "listbox" } as object)}
              >
                {hits.length === 0 ? null : (
                  <Section title={t("palette.results")}>
                    {options.filter((option) => option.type === "hit").map(optionRow)}
                  </Section>
                )}
                {found.length === 0 ? null : (
                  <Section title={t("palette.commands")}>
                    {options.filter((option) => option.type === "command").map(optionRow)}
                  </Section>
                )}
              </View>
            </ScrollView>
            {floating && Platform.OS === "web" ? (
              <View
                aria-hidden
                className="flex-row"
                style={{
                  gap: 16,
                  paddingHorizontal: 20,
                  paddingVertical: 12,
                  borderTopWidth: 1,
                  borderTopColor: c.divider,
                  backgroundColor: c["surface-hover"],
                }}
              >
                <Hint keys="↑↓" text={t("palette.hints.move")} />
                <Hint keys="↵" text={t("palette.hints.open")} />
                {isTauri() ? null : <Hint keys="⌘↵" text={t("palette.hints.newTab")} />}
                <Text variant="meta" weight={400} tone="muted" style={{ marginLeft: "auto" }}>
                  {t("palette.hints.only")}
                </Text>
              </View>
            ) : null}
          </View>
        </View>
      </ThemeScope>
    </Modal>
  );
}

function Section({ title, children }: { title: string; children: ReactNode }) {
  return (
    <View role="group" aria-label={title}>
      <Text
        variant="eyebrow"
        tone="subtle"
        style={{ paddingHorizontal: 12, paddingTop: 8, paddingBottom: 4 }}
      >
        {title}
      </Text>
      {children}
    </View>
  );
}

function RowTile({ icon, kind }: { icon: IconMeaning; kind?: string }) {
  const c = themes[useScheme()];
  const [bg, fg] =
    kind !== undefined && kind in tiles ? tiles[kind as Tile] : (["surface-2", "ink-2"] as const);
  return (
    <View
      aria-hidden
      className="items-center justify-center"
      style={{ width: 32, height: 32, borderRadius: 9, backgroundColor: c[bg] }}
    >
      <Icon icon={icon} size={16} strokeWidth={2} color={c[fg]} />
    </View>
  );
}

/** A found item: the match marked in its title, its kind, and where it was found (AR1). */
function HitBody({ hit, term, selected }: { hit: SearchHit; term: string; selected: boolean }) {
  const { t, i18n } = useTranslation();
  const c = themes[useScheme()];
  const [before, match, after] = splitMatch(hit.item.title, term, i18n.language);
  const label = kindLabel(hit.item.kind);
  const where =
    hit.field === "title"
      ? null
      : hit.field === "tag" && hit.snippet !== null
        ? t("search.byTag", { tag: hit.snippet })
        : t(`search.fields.${hit.field}`);
  const meta = [
    t(`items.kinds.${label}`),
    where,
    hit.item.archived_at === null ? null : t("items.state.archived"),
  ].filter((part) => part !== null);
  return (
    <>
      <RowTile icon={label} kind={label} />
      <View className="flex-1">
        <Text numberOfLines={2}>
          {before}
          {match === "" ? null : (
            <Text weight={700} style={{ backgroundColor: c["amber-soft"] }}>
              {match}
            </Text>
          )}
          {after}
        </Text>
        {hit.field === "content" && hit.snippet !== null ? (
          <Text variant="meta" weight={400} tone="muted" numberOfLines={2}>
            {hit.snippet}
          </Text>
        ) : null}
      </View>
      <Text variant="meta" weight={400} tone={selected ? "strong" : "muted"}>
        {meta.join(" · ")}
      </Text>
    </>
  );
}

function Keys({ text }: { text: string }) {
  const c = themes[useScheme()];
  return (
    <View
      aria-hidden
      style={{
        paddingHorizontal: 7,
        paddingVertical: 1,
        borderRadius: 6,
        backgroundColor: c["surface-2"],
      }}
    >
      <Text variant="meta" weight={600} tone="muted" style={{ fontSize: 12 }}>
        {text}
      </Text>
    </View>
  );
}

function Hint({ keys, text }: { keys: string; text: string }) {
  return (
    <Text variant="meta" weight={400} tone="muted">
      <Text variant="meta" weight={700} tone="muted">
        {keys}
      </Text>
      {` ${text}`}
    </Text>
  );
}
