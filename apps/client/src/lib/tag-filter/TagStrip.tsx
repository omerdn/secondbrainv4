import { useApi } from "@secondbrain/api-client/react";
import {
  IconButton,
  TagChip,
  Text,
  themes,
  useBreakpoint,
  useReducedMotion,
  useScheme,
} from "@secondbrain/ui";
import { useQuery } from "@tanstack/react-query";
import { type ReactNode, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import {
  type NativeScrollEvent,
  type NativeSyntheticEvent,
  ScrollView,
  type ScrollViewInstance,
  View,
} from "react-native";

import { personalColor, useTagColors } from "@/lib/tags";

import { useTagFilter } from "./TagFilterProvider";

/** Height of the floating strip box on wide screens; half of it overlaps the top bar (E5). */
export const STRIP_BOX_HEIGHT = 44;

/** Widest the floating box gets; past it the tags scroll inside. */
const STRIP_BOX_MAX_WIDTH = 720;

/** Share of the visible width one arrow press scrolls. */
const PAGE_SHARE = 0.8;

/**
 * The strip of tags at the top of the app (PRD E5). Choosing tags narrows every main screen to
 * items carrying any of them (E6). Hidden when the user has no tags yet.
 *
 * Wide screens (T7.6.9): a box centered on the top bar's bottom edge, half over the bar and half
 * over the content. When the tags overflow, the edges fade and arrows scroll a page; an arrow is
 * off at its end. Phones keep the plain row under the search bar; touch scrolling works on both.
 */
export function TagStrip() {
  const { t } = useTranslation();
  const api = useApi();
  const filter = useTagFilter();
  const compact = useBreakpoint() === "compact";
  const [room, setRoom] = useState(STRIP_BOX_MAX_WIDTH);
  const tags = useQuery({ queryKey: ["tags"], queryFn: api.tags.list });
  const colorOf = useTagColors(tags.data);
  if (tags.data === undefined || tags.data.length === 0) return null;
  const active = filter.selected.length > 0;
  const chips = tags.data.map((tag) => (
    <TagChip
      key={tag.id}
      label={tag.name}
      teamColor={colorOf(tag)}
      color={personalColor(tag)}
      selected={filter.selected.includes(tag.id)}
      accessibilityLabel={t("tagFilter.chip", { name: tag.name })}
      onPress={() => {
        filter.toggle(tag.id);
      }}
    />
  ));
  const clear = active ? (
    <IconButton icon="clear" label={t("tagFilter.clear")} onPress={filter.clear} />
  ) : null;
  const notice = filter.failed ? (
    <Text variant="caption" tone="danger" className="text-center">
      {t("tagFilter.failed")}
    </Text>
  ) : filter.truncated ? (
    <Text variant="caption" tone="muted" className="text-center">
      {t("tagFilter.truncated")}
    </Text>
  ) : null;

  if (compact) {
    return (
      <View testID="tag-strip" className="gap-1 py-2" accessibilityLabel={t("tagFilter.label")}>
        <ScrollView
          horizontal
          showsHorizontalScrollIndicator={false}
          contentContainerStyle={{ flexGrow: 1, justifyContent: "center", alignItems: "center" }}
          contentContainerClassName="gap-2 px-4"
        >
          {chips}
          {clear}
        </ScrollView>
        {notice}
      </View>
    );
  }
  return (
    <View
      testID="tag-strip"
      accessibilityLabel={t("tagFilter.label")}
      className="items-center gap-1 px-4 pb-2"
      style={{ zIndex: 10 }}
      onLayout={(event) => {
        setRoom(event.nativeEvent.layout.width - 32);
      }}
    >
      <View
        testID="tag-strip-box"
        className="flex-row items-center gap-1 rounded-full border border-border bg-surface px-1 shadow-sm"
        style={{
          height: STRIP_BOX_HEIGHT,
          marginTop: -STRIP_BOX_HEIGHT / 2,
          maxWidth: Math.max(0, Math.min(STRIP_BOX_MAX_WIDTH, room)),
        }}
      >
        <Slider>{chips}</Slider>
        {clear}
      </View>
      {notice}
    </View>
  );
}

/** Sideways scrolling with edge fades and page arrows, shown only when the content overflows. */
function Slider({ children }: { children: ReactNode }) {
  const { t } = useTranslation();
  const reduced = useReducedMotion();
  const surface = themes[useScheme()].surface;
  const scroller = useRef<ScrollViewInstance>(null);
  const [view, setView] = useState({ x: 0, width: 0, content: 0 });
  const overflow = view.content > view.width + 1;
  const atStart = view.x <= 1;
  const atEnd = view.x + view.width >= view.content - 1;
  const page = (direction: 1 | -1) => {
    const max = Math.max(0, view.content - view.width);
    const x = Math.min(max, Math.max(0, view.x + direction * view.width * PAGE_SHARE));
    scroller.current?.scrollTo({ x, animated: !reduced });
    // Web fires no scroll event for an instant jump; keep the arrows in step either way.
    setView((current) => ({ ...current, x }));
  };
  const onScroll = (event: NativeSyntheticEvent<NativeScrollEvent>) => {
    const x = event.nativeEvent.contentOffset.x;
    setView((current) => (current.x === x ? current : { ...current, x }));
  };
  return (
    <>
      {overflow ? (
        <IconButton
          icon="back"
          size="sm"
          label={t("tagFilter.previous")}
          disabled={atStart}
          onPress={() => {
            page(-1);
          }}
        />
      ) : null}
      <View className="relative flex-shrink" style={{ minWidth: 0 }}>
        <ScrollView
          ref={scroller}
          testID="tag-strip-scroll"
          horizontal
          showsHorizontalScrollIndicator={false}
          scrollEventThrottle={32}
          onScroll={onScroll}
          onLayout={(event) => {
            const width = event.nativeEvent.layout.width;
            setView((current) => ({ ...current, width }));
          }}
          onContentSizeChange={(content) => {
            setView((current) => ({ ...current, content }));
          }}
          contentContainerClassName="items-center gap-2 px-2"
        >
          {children}
        </ScrollView>
        {overflow && !atStart ? <Fade side="left" color={surface} /> : null}
        {overflow && !atEnd ? <Fade side="right" color={surface} /> : null}
      </View>
      {overflow ? (
        <IconButton
          icon="forward"
          size="sm"
          label={t("tagFilter.next")}
          disabled={atEnd}
          onPress={() => {
            page(1);
          }}
        />
      ) : null}
    </>
  );
}

/** Steps of the edge fade: no gradient package is needed (ADR-0026). */
const FADE_STEPS = [0.85, 0.6, 0.4, 0.22, 0.1];
const FADE_STEP_WIDTH = 6;

function Fade({ side, color }: { side: "left" | "right"; color: string }) {
  return (
    <View
      testID={`tag-strip-fade-${side}`}
      pointerEvents="none"
      accessibilityElementsHidden
      importantForAccessibility="no"
      className="absolute bottom-0 top-0 flex-row"
      style={[side === "left" ? { left: 0 } : { right: 0, flexDirection: "row-reverse" }]}
    >
      {FADE_STEPS.map((opacity) => (
        <View key={opacity} style={{ width: FADE_STEP_WIDTH, backgroundColor: color, opacity }} />
      ))}
    </View>
  );
}
