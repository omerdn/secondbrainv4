import { duration, easing, Icon, IconButton, useReducedMotion } from "@secondbrain/ui";
import { type ReactNode, useLayoutEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Animated, PanResponder, type PanResponderInstance, View } from "react-native";

import { dropIndex, moveTag } from "./order";

interface Row {
  id: string;
  name: string;
}

/**
 * A list the person sorts by hand (PRD E5a, T7.6.12): each row has a handle to drag it and
 * up/down buttons for keyboards and screen readers (ADR-0012). Rows glide to their new place;
 * with reduced motion they jump. `onReorder` gets the whole new order of ids.
 */
export function SortableTags<T extends Row>({
  items,
  onReorder,
  renderRow,
}: {
  items: readonly T[];
  onReorder: (ids: string[]) => void;
  renderRow: (item: T) => ReactNode;
}) {
  const reduced = useReducedMotion();
  const offsets = useRef(new Map<string, Animated.Value>()).current;
  const heights = useRef(new Map<string, number>()).current;
  const lastIndex = useRef(new Map<string, number>()).current;
  /** The dropped row starts its glide where the pointer let it go. */
  const dropped = useRef<{ id: string; from: number } | null>(null);
  const [dragging, setDragging] = useState<string | null>(null);

  const offsetOf = (id: string) => {
    let value = offsets.get(id);
    if (value === undefined) {
      value = new Animated.Value(0);
      offsets.set(id, value);
    }
    return value;
  };
  const rowHeight = (id: string) => heights.get(id) ?? 48;

  useLayoutEffect(() => {
    items.forEach((item, index) => {
      const before = lastIndex.get(item.id);
      lastIndex.set(item.id, index);
      const offset = offsetOf(item.id);
      let start: number | null = null;
      if (dropped.current?.id === item.id) {
        start = dropped.current.from;
        dropped.current = null;
      } else if (before !== undefined && before !== index) {
        start = (before - index) * rowHeight(item.id);
      }
      if (start === null) return;
      if (reduced) {
        offset.setValue(0);
        return;
      }
      offset.setValue(start);
      Animated.timing(offset, {
        toValue: 0,
        duration: duration.fast,
        easing: easing.smoothOut,
        useNativeDriver: false,
      }).start();
    });
    // Only a new order moves rows.
  }, [items, reduced]);

  const ids = items.map((item) => item.id);
  const move = (from: number, to: number) => {
    if (from === to) return;
    onReorder(moveTag(ids, from, to));
  };

  return (
    <View className="gap-3">
      {items.map((item, index) => (
        <SortableRow
          key={item.id}
          item={item}
          index={index}
          count={items.length}
          offset={offsetOf(item.id)}
          lifted={dragging === item.id}
          onLayoutHeight={(height) => heights.set(item.id, height)}
          onLift={() => {
            setDragging(item.id);
          }}
          onDrop={(dy) => {
            setDragging(null);
            const height = rowHeight(item.id);
            const to = dropIndex(index, dy, height, items.length);
            const offset = offsetOf(item.id);
            if (to === index) {
              if (reduced) offset.setValue(0);
              else
                Animated.timing(offset, {
                  toValue: 0,
                  duration: duration.fast,
                  easing: easing.smoothOut,
                  useNativeDriver: false,
                }).start();
              return;
            }
            dropped.current = { id: item.id, from: (index - to) * height + dy };
            move(index, to);
          }}
          onMove={(to) => {
            move(index, to);
          }}
        >
          {renderRow(item)}
        </SortableRow>
      ))}
    </View>
  );
}

function SortableRow({
  item,
  index,
  count,
  offset,
  lifted,
  onLayoutHeight,
  onLift,
  onDrop,
  onMove,
  children,
}: {
  item: Row;
  index: number;
  count: number;
  offset: Animated.Value;
  lifted: boolean;
  onLayoutHeight: (height: number) => void;
  onLift: () => void;
  onDrop: (dy: number) => void;
  onMove: (to: number) => void;
  children: ReactNode;
}) {
  const { t } = useTranslation();
  // The responder outlives renders; it reads the latest callbacks through a ref.
  const latest = useRef({ onLift, onDrop });
  latest.current = { onLift, onDrop };
  const pan = useRef<PanResponderInstance>(
    PanResponder.create({
      onStartShouldSetPanResponder: () => true,
      onMoveShouldSetPanResponder: () => true,
      onPanResponderTerminationRequest: () => false,
      onPanResponderGrant: () => {
        latest.current.onLift();
      },
      onPanResponderMove: (_event, gesture) => {
        offset.setValue(gesture.dy);
      },
      onPanResponderRelease: (_event, gesture) => {
        latest.current.onDrop(gesture.dy);
      },
      onPanResponderTerminate: () => {
        latest.current.onDrop(0);
      },
    }),
  ).current;

  return (
    <Animated.View
      testID={`sortable-${item.id}`}
      onLayout={(event) => {
        onLayoutHeight(event.nativeEvent.layout.height);
      }}
      style={{
        transform: [{ translateY: offset }],
        zIndex: lifted ? 10 : 0,
        opacity: lifted ? 0.85 : 1,
      }}
    >
      <View className="flex-row items-center gap-1">
        <View
          {...pan.panHandlers}
          accessible
          accessibilityLabel={t("tags.dragOf", { name: item.name })}
          accessibilityHint={t("tags.dragHint")}
          className="h-10 w-8 items-center justify-center"
          style={{ cursor: "grab", userSelect: "none" } as object}
        >
          <Icon icon="drag" size={18} tone="muted" />
        </View>
        <View className="flex-1">{children}</View>
        <IconButton
          icon="moveUp"
          label={t("tags.moveUpOf", { name: item.name })}
          disabled={index === 0}
          onPress={() => {
            onMove(index - 1);
          }}
        />
        <IconButton
          icon="moveDown"
          label={t("tags.moveDownOf", { name: item.name })}
          disabled={index === count - 1}
          onPress={() => {
            onMove(index + 1);
          }}
        />
      </View>
    </Animated.View>
  );
}
