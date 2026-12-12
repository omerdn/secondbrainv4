import { EmptyState, Icon, layout, Text, themes, useScheme } from "@secondbrain/ui";
import { createContext, type ReactNode, useContext, useEffect } from "react";
import { useTranslation } from "react-i18next";
import { ScrollView, View } from "react-native";

import { destinations, type Section, settings } from "./nav";

/** Where a {@link Screen} is drawn: as a page in the shell, or as the body of a detail modal. */
export type ScreenFrame =
  | { mode: "page" }
  | {
      mode: "modal";
      setTitle: (title: string) => void;
      /** The item the body shows; the modal puts its people and settings icons (T7.6.6). */
      setItem: (id: string | null) => void;
    };

export const ScreenFrameContext = createContext<ScreenFrame>({ mode: "page" });

/**
 * Page frame inside the shell: title and scrollable content, width-limited on wide screens.
 * `width="form"` keeps forms and settings in a narrower, readable column (T0.7.5).
 */
export function Screen({
  title,
  item,
  width = "content",
  header,
  children,
}: {
  title: string;
  /** In a detail modal: the shown item, whose people and settings icons the modal header gets. */
  item?: string;
  width?: "content" | "form" | "today" | "wide" | "board";
  /**
   * Replaces the plain title with the screen's own top (Today's greeting, design: Bugün). It
   * must still name the page with a header.
   */
  header?: ReactNode;
  children: ReactNode;
}) {
  const frame = useContext(ScreenFrameContext);
  const inModal = frame.mode === "modal";
  const setTitle = inModal ? frame.setTitle : undefined;
  const setItem = inModal ? frame.setItem : undefined;
  useEffect(() => {
    setTitle?.(title);
  }, [setTitle, title]);
  useEffect(() => {
    setItem?.(item ?? null);
  }, [setItem, item]);
  // In a detail modal (UX3) the modal draws the title and scrolls; the screen is just its body.
  if (inModal) return <View className="gap-4">{children}</View>;
  // Today is drawn 1120 wide (design: Bugün masaüstü); the task board takes the whole width.
  const maxWidth =
    width === "form"
      ? layout.formMaxWidth
      : width === "today"
        ? 1120
        : width === "wide"
          ? 1200
          : width === "board"
            ? undefined
            : layout.contentMaxWidth;
  return (
    <ScrollView className="flex-1" contentContainerClassName="px-4 pb-8 md:px-8">
      <View className="w-full gap-4 self-center" style={{ maxWidth }}>
        {header === undefined ? (
          <Text variant="page" className="pt-4 md:pt-8">
            {title}
          </Text>
        ) : (
          <>
            {/* The page keeps its name for screen readers; the custom top is what is seen. */}
            <Text variant="page" style={visuallyHidden}>
              {title}
            </Text>
            {header}
          </>
        )}
        {children}
      </View>
    </ScrollView>
  );
}

const visuallyHidden = {
  position: "absolute",
  width: 1,
  height: 1,
  overflow: "hidden",
  opacity: 0,
} as const;

/** Stand-in for a section that later tasks fill in: its icon and what it will hold. */
export function PlaceholderScreen({ section }: { section: Section }) {
  const { t } = useTranslation();
  const colors = themes[useScheme()];
  const icon = [...destinations, settings].find((d) => d.key === section)?.icon;
  return (
    <Screen title={t(`nav.${section}`)}>
      <EmptyState
        icon={
          icon !== undefined ? (
            <Icon icon={icon} size={40} color={colors["ink-muted"]} />
          ) : undefined
        }
        title={t("common.comingSoon.title")}
        description={t(`common.comingSoon.sections.${section}`)}
      />
    </Screen>
  );
}
