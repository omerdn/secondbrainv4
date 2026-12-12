import { useApi, useIdempotentMutation } from "@secondbrain/api-client/react";
import type {
  Board,
  BoardCard,
  BoardColumn,
  MoveBoardTaskRequest,
  UpdateBoardColumnRequest,
} from "@secondbrain/api-types";
import {
  Button,
  EmptyState,
  Icon,
  Input,
  Sheet,
  StatePressable,
  Text,
  themes,
  useScheme,
  webTransition,
} from "@secondbrain/ui";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { type ComponentRef, type ReactNode, useCallback, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { type HostInstance, Pressable, ScrollView, View } from "react-native";

import { TaskRing } from "@/lib/complete-task";
import { navItem } from "@/lib/shortcuts";
import {
  autoScrollStep,
  type CardLayout,
  cardOffsets,
  type ColumnLayout,
  type DropTarget,
  dropTarget,
  indicatorPosition,
  isNoOp,
  type Rect,
  virtualCardLayouts,
  visibleWindow,
} from "@/lib/dnd/board";
import { useOpenItem } from "@/lib/detail";
import { useTagFilter } from "@/lib/tag-filter";

import { ColumnHeader } from "./ColumnHeader";

import {
  applyMove,
  cardStepTarget,
  columnStepTarget,
  dueChip,
  filterBoard,
  isLate,
  moveRequest,
  pressOpensCard,
  type QuickFilter,
  quickFilterBoard,
  toDndBoard,
} from "./boardModel";
import {
  DragHandle,
  type DragOffset,
  DragOverlay,
  useDragOffset,
  useWebPointer,
} from "./dragLayer";

const BOARD_KEY = ["board"];
const COLUMN_WIDTH = 300;
const COLUMN_MAX_HEIGHT = 480;
/** A card until it is measured. */
const CARD_HEIGHT_ESTIMATE = 72;
const CARD_GAP = 8;
/** Cards kept rendered beyond each edge of a column's viewport. */
const OVERSCAN = 4;
const AUTO_SCROLL_TICK_MS = 16;
/** Ticks between re-measuring the board while it auto-scrolls. */
const REMEASURE_TICKS = 4;

function measure(view: HostInstance | null): Promise<Rect | null> {
  return new Promise((resolve) => {
    if (view === null) {
      resolve(null);
      return;
    }
    view.measureInWindow((x, y, width, height) => {
      resolve({ x, y, width, height });
    });
  });
}

interface Drag {
  card: BoardCard;
  /** Card rectangle relative to the board root when the drag started. */
  origin: Rect;
}

const isFinished = (card: BoardCard): boolean =>
  card.subtasks_total > 0 && card.subtasks_done === card.subtasks_total;

/** A task card (design: Görevler): ring, title, steps and the due day. */
function CardBody({ card, today }: { card: BoardCard; today: string }) {
  const { t } = useTranslation();
  const c = themes[useScheme()];
  const late = isLate(card, today);
  const chip = dueChip(card.due_date, today);
  const ready = isFinished(card);
  const share = card.subtasks_total === 0 ? 0 : card.subtasks_done / card.subtasks_total;
  const months = t("board.monthsShort", { returnObjects: true }) as readonly string[];
  const chipText =
    chip.kind === "none"
      ? t("board.noDate")
      : chip.kind === "date"
        ? `${chip.day} ${months[chip.month - 1] ?? ""}`
        : t(`board.due.${chip.kind}`, { count: chip.days });
  return (
    <View
      className="flex-row"
      style={{
        gap: 4,
        backgroundColor: c.surface,
        borderWidth: 1,
        borderColor: c.border,
        borderRadius: 14,
        paddingVertical: 12,
        paddingLeft: 6,
        paddingRight: 14,
      }}
    >
      {/* The ring itself lies over the card (DraggableCard): a button inside one is no button. */}
      <View style={{ width: 40 }} />
      <View className="flex-1" style={{ gap: 10 }}>
        <Text weight={600} style={{ fontSize: 15, lineHeight: 22 }}>
          {card.title}
        </Text>
        {share > 0 ? (
          <View
            aria-hidden
            style={{ height: 4, borderRadius: 999, backgroundColor: c["segmented-bg"] }}
          >
            <View
              style={{
                height: 4,
                width: `${Math.round(share * 100)}%`,
                borderRadius: 999,
                backgroundColor: c.primary,
              }}
            />
          </View>
        ) : null}
        <View className="flex-row items-center" style={{ gap: 8 }}>
          <View className="flex-row items-center" style={{ gap: 6 }}>
            <Icon icon="subtasks" size={14} color={ready ? c["primary-ink"] : c["ink-muted"]} />
            <Text
              variant="meta"
              weight={ready ? 600 : 400}
              tone={ready ? "primary" : "muted"}
              numeric
            >
              {ready
                ? t("board.progressDone", { done: card.subtasks_done, total: card.subtasks_total })
                : t("board.progress", { done: card.subtasks_done, total: card.subtasks_total })}
            </Text>
          </View>
          <View
            style={{
              marginLeft: "auto",
              borderRadius: 8,
              paddingHorizontal: chip.kind === "none" ? 0 : 8,
              paddingVertical: 2,
              backgroundColor:
                chip.kind === "none" ? "transparent" : late ? c["danger-soft"] : c["surface-2"],
            }}
          >
            <Text
              variant="meta"
              weight={chip.kind === "none" ? 400 : late ? 700 : 600}
              tone={chip.kind === "none" ? "subtle" : late ? "danger" : "strong"}
              style={{ fontSize: 12 }}
            >
              {chipText}
            </Text>
          </View>
        </View>
      </View>
    </View>
  );
}

function DraggableCard({
  card,
  today,
  lifted,
  offset,
  registerRef,
  onStart,
  onMove,
  onEnd,
  onOpen,
  onMenu,
}: {
  card: BoardCard;
  today: string;
  lifted: boolean;
  offset: DragOffset;
  registerRef: (view: HostInstance | null) => void;
  onStart: (id: string) => Promise<void>;
  onMove: (id: string, x: number, y: number) => void;
  onEnd: (id: string, canceled: boolean, x: number, y: number) => Promise<void>;
  onOpen: () => void;
  onMenu: () => void;
}) {
  const { t } = useTranslation();
  const id = card.task_id;
  // G7 (T7.6.4): no visible "move" button. Cards move by drag and drop; the column menu stays
  // reachable as a screen reader action and, on the web, with the M key on a focused card.
  const keyboard = {
    onKeyDown: (event: { key?: string; preventDefault?: () => void }) => {
      if (event.key === "m" || event.key === "M" || event.key === "ContextMenu") {
        event.preventDefault?.();
        onMenu();
      }
    },
  };
  return (
    <DragHandle id={id} offset={offset} onStart={onStart} onMove={onMove} onEnd={onEnd}>
      <View
        ref={registerRef}
        collapsable={false}
        testID={`card-${id}`}
        style={{ opacity: lifted ? 0.3 : 1 }}
        {...keyboard}
      >
        <Pressable
          {...navItem("task", id)}
          accessibilityRole="button"
          accessibilityLabel={t("board.openCard", { title: card.title })}
          accessibilityHint={t("board.moveHint")}
          accessibilityActions={[
            { name: "activate" },
            { name: "move", label: t("board.moveCard", { title: card.title }) },
          ]}
          onAccessibilityAction={(event) => {
            if (event.nativeEvent.actionName === "move") onMenu();
            else onOpen();
          }}
          onPress={onOpen}
          // The column clips what is outside the card, so the focus ring sits inside it.
          style={{ borderRadius: 14, outlineOffset: -2 }}
        >
          {/* Below the ring: a browser draws positioned children over their parent's outline. */}
          <View style={{ zIndex: -1 }}>
            <CardBody card={card} today={today} />
          </View>
        </Pressable>
        <View style={{ position: "absolute", top: 2, left: 5 }}>
          <TaskRing id={id} title={card.title} done={isFinished(card)} late={isLate(card, today)} />
        </View>
      </View>
    </DragHandle>
  );
}

/** What the board needs from a column while dragging. */
interface ColumnHandle {
  /** Every card's window rectangle, rendered or not. */
  cards: () => Promise<CardLayout[]>;
  viewport: () => Promise<Rect | null>;
  /** Scrolls by `delta`; returns whether the position changed. */
  scrollBy: (delta: number) => boolean;
}

/**
 * A column's cards, rendering only those near the viewport (T2.1.7). Rows are positioned
 * absolutely from measured heights, so the card being dragged can stay mounted (its gesture
 * lives on it) even after auto-scroll carries it out of the window.
 */
function ColumnCards({
  cards,
  draggedId,
  indicator,
  emptyLabel,
  register,
  renderCard,
}: {
  cards: readonly BoardCard[];
  draggedId: string;
  /** Display position of the drop indicator in this column. */
  indicator: number | null;
  emptyLabel: string;
  register: (handle: ColumnHandle | null) => void;
  renderCard: (card: BoardCard) => ReactNode;
}) {
  const scrollRef = useRef<ComponentRef<typeof ScrollView>>(null);
  const viewportRef = useRef<HostInstance>(null);
  const heights = useRef(new Map<string, number>());
  const scrollTop = useRef(0);
  const viewportHeight = useRef(COLUMN_MAX_HEIGHT);
  const idsRef = useRef<string[]>([]);
  const [, rerender] = useState(0);
  const [windowTop, setWindowTop] = useState(0);

  const ids = cards.map((card) => card.task_id);
  idsRef.current = ids;
  const layout = () => cardOffsets(idsRef.current, heights.current, CARD_HEIGHT_ESTIMATE, CARD_GAP);
  const { offsets, total } = layout();
  const range = visibleWindow(offsets, windowTop, COLUMN_MAX_HEIGHT, OVERSCAN);
  const draggedIndex = ids.indexOf(draggedId);
  const shown = offsets.filter(
    (_, index) => (index >= range.first && index < range.last) || index === draggedIndex,
  );
  const byId = new Map(cards.map((card) => [card.task_id, card]));

  const follow = (top: number) => {
    scrollTop.current = top;
    // Re-render only when the set of cards could change.
    setWindowTop((current) =>
      Math.abs(current - top) >= CARD_HEIGHT_ESTIMATE / 2 ? top : current,
    );
  };

  useEffect(() => {
    register({
      cards: async () => {
        const viewport = await measure(viewportRef.current);
        if (viewport === null) {
          return [];
        }
        const { offsets: current } = cardOffsets(
          idsRef.current,
          heights.current,
          CARD_HEIGHT_ESTIMATE,
          CARD_GAP,
        );
        return virtualCardLayouts(
          current,
          viewport.y - scrollTop.current,
          viewport.x,
          viewport.width,
        );
      },
      viewport: () => measure(viewportRef.current),
      scrollBy: (delta) => {
        const { total: height } = cardOffsets(
          idsRef.current,
          heights.current,
          CARD_HEIGHT_ESTIMATE,
          CARD_GAP,
        );
        const limit = Math.max(0, height - viewportHeight.current);
        const next = Math.max(0, Math.min(limit, scrollTop.current + delta));
        if (next === scrollTop.current) {
          return false;
        }
        scrollRef.current?.scrollTo({ y: next, animated: false });
        follow(next);
        return true;
      },
    });
    return () => {
      register(null);
    };
    // `register` is recreated by the parent; the handle reads everything through refs.
  }, []);

  if (cards.length === 0) {
    return (
      <View ref={viewportRef} collapsable={false} className="gap-2">
        {indicator !== null ? <Indicator /> : null}
        <Text variant="meta" tone="muted">
          {emptyLabel}
        </Text>
      </View>
    );
  }
  const indicatorTop =
    indicator === null
      ? null
      : indicator >= offsets.length
        ? total + 2
        : Math.max(0, (offsets[indicator]?.top ?? 0) - CARD_GAP / 2 - 2);
  return (
    <View ref={viewportRef} collapsable={false}>
      <ScrollView
        ref={scrollRef}
        style={{ maxHeight: COLUMN_MAX_HEIGHT }}
        scrollEventThrottle={16}
        onLayout={(event) => {
          viewportHeight.current = event.nativeEvent.layout.height;
        }}
        onScroll={(event) => {
          follow(event.nativeEvent.contentOffset.y);
        }}
      >
        <View style={{ height: total + (indicator === offsets.length ? CARD_GAP : 0) }}>
          {shown.map((row) => {
            const card = byId.get(row.id);
            return card === undefined ? null : (
              <View
                key={row.id}
                style={{ position: "absolute", top: row.top, left: 0, right: 0 }}
                onLayout={(event) => {
                  const height = event.nativeEvent.layout.height;
                  if (heights.current.get(row.id) !== height) {
                    heights.current.set(row.id, height);
                    rerender((version) => version + 1);
                  }
                }}
              >
                {renderCard(card)}
              </View>
            );
          })}
          {indicatorTop !== null ? (
            <View style={{ position: "absolute", top: indicatorTop, left: 0, right: 0 }}>
              <Indicator />
            </View>
          ) : null}
        </View>
      </ScrollView>
    </View>
  );
}

function Indicator() {
  return <View testID="drop-indicator" className="h-1 rounded-full bg-primary" />;
}

/** Keyboard and screen-reader alternative to dragging (ADR-0018). */
function MoveCardSheet({
  board,
  card,
  columnName,
  onMove,
  onClose,
}: {
  board: Board;
  card: BoardCard | null;
  columnName: (column: BoardColumn) => string;
  onMove: (taskId: string, target: DropTarget) => void;
  onClose: () => void;
}) {
  const { t } = useTranslation();
  if (card === null) {
    return null;
  }
  const id = card.task_id;
  const current = board.columns.find((c) => c.cards.some((x) => x.task_id === id));
  const step = (direction: "up" | "down") => cardStepTarget(board, id, direction);
  const stepTo = (direction: "up" | "down") => {
    const target = step(direction);
    if (target !== null) {
      onMove(id, target);
    }
  };
  return (
    <Sheet visible onClose={onClose} title={card.title} closeLabel={t("tags.close")}>
      <View className="gap-2">
        <View className="flex-row gap-2">
          <Button
            title={t("board.up")}
            variant="secondary"
            size="sm"
            disabled={step("up") === null}
            onPress={() => {
              stepTo("up");
            }}
          />
          <Button
            title={t("board.down")}
            variant="secondary"
            size="sm"
            disabled={step("down") === null}
            onPress={() => {
              stepTo("down");
            }}
          />
        </View>
        <Text variant="small" weight={600}>
          {t("board.moveToColumn")}
        </Text>
        {board.columns
          .filter((column) => column.id !== current?.id)
          .map((column) => (
            <Button
              key={column.id}
              title={columnName(column)}
              variant="secondary"
              onPress={() => {
                onMove(id, { columnId: column.id, index: column.cards.length });
                onClose();
              }}
            />
          ))}
      </View>
    </Sheet>
  );
}

type ColumnChange =
  | { type: "create"; name: string }
  | { type: "update"; id: string; body: UpdateBoardColumnRequest }
  | { type: "delete"; id: string };

function BoardColumns({ board, today }: { board: Board; today: string }) {
  const { t } = useTranslation();
  const api = useApi();
  const client = useQueryClient();
  const openItem = useOpenItem();
  const [drag, setDrag] = useState<Drag | null>(null);
  const [target, setTarget] = useState<DropTarget | null>(null);
  const [menuCardId, setMenuCardId] = useState<string | null>(null);
  const [newColumn, setNewColumn] = useState("");
  const [addingColumn, setAddingColumn] = useState(false);
  const c = themes[useScheme()];
  const [failed, setFailed] = useState(false);

  const rootRef = useRef<HostInstance>(null);
  const boardScrollRef = useRef<ComponentRef<typeof ScrollView>>(null);
  const boardViewportRef = useRef<HostInstance>(null);
  const boardScrollX = useRef(0);
  const boardContentWidth = useRef(0);
  const boardWidth = useRef(0);
  const pointer = useRef<{ x: number; y: number } | null>(null);
  const columnHandles = useRef(new Map<string, ColumnHandle>());
  const columnRefs = useRef(new Map<string, HostInstance>());
  const cardRefs = useRef(new Map<string, HostInstance>());
  const layouts = useRef<ColumnLayout[]>([]);
  const targetRef = useRef<DropTarget | null>(null);
  const boardRef = useRef(board);
  boardRef.current = board;
  const measuring = useRef<Promise<void>>(Promise.resolve());
  const offset = useDragOffset();
  const dragging = useRef(false);
  const dragIdRef = useRef("");
  const lastDropAt = useRef<number | null>(null);

  const move = useIdempotentMutation<Board, { taskId: string; body: MoveBoardTaskRequest }>(
    ({ taskId, body }, idempotencyKey) => api.board.moveTask(taskId, body, { idempotencyKey }),
    {
      onSuccess: (next) => {
        client.setQueryData(BOARD_KEY, next);
      },
      onError: async () => {
        setFailed(true);
        await client.invalidateQueries({ queryKey: BOARD_KEY });
      },
    },
  );
  const columnChange = useIdempotentMutation<Board | void, ColumnChange>(
    (change, idempotencyKey) => {
      const options = { idempotencyKey };
      switch (change.type) {
        case "create":
          return api.board.createColumn({ name: change.name }, options);
        case "update":
          return api.board.updateColumn(change.id, change.body, options);
        case "delete":
          return api.board.deleteColumn(change.id, options);
      }
    },
    {
      onMutate: () => {
        setFailed(false);
      },
      onSuccess: async (_next, change) => {
        if (change.type === "create") {
          setNewColumn("");
          setAddingColumn(false);
        }
        await client.invalidateQueries({ queryKey: BOARD_KEY });
      },
      onError: () => {
        setFailed(true);
      },
    },
  );

  const place = useCallback(
    (taskId: string, drop: DropTarget) => {
      const current = boardRef.current;
      const body = moveRequest(current, taskId, drop);
      if (body === null || isNoOp(toDndBoard(current), taskId, drop)) {
        return;
      }
      setFailed(false);
      // Shown at once; a failed save reloads the real order.
      client.setQueryData(BOARD_KEY, applyMove(current, taskId, drop));
      move.mutate({ taskId, body });
    },
    [client, move],
  );

  const refreshLayouts = useCallback(async () => {
    const measured = await Promise.all(
      boardRef.current.columns.map(async (column) => ({
        id: column.id,
        rect: await measure(columnRefs.current.get(column.id) ?? null),
        cards: (await columnHandles.current.get(column.id)?.cards()) ?? [],
      })),
    );
    layouts.current = measured.flatMap((column) =>
      column.rect === null ? [] : [{ id: column.id, rect: column.rect, cards: column.cards }],
    );
  }, []);

  const measureBoard = useCallback(
    async (cardId: string) => {
      const root = await measure(rootRef.current);
      await refreshLayouts();
      const rect = await measure(cardRefs.current.get(cardId) ?? null);
      const card = boardRef.current.columns
        .flatMap((c) => c.cards)
        .find((c) => c.task_id === cardId);
      if (root === null || rect === null || card === undefined) {
        return;
      }
      setDrag({ card, origin: { ...rect, x: rect.x - root.x, y: rect.y - root.y } });
    },
    [refreshLayouts],
  );

  const start = useCallback(
    (cardId: string) => {
      dragging.current = true;
      pointer.current = null;
      measuring.current = measureBoard(cardId);
      return measuring.current;
    },
    [measureBoard],
  );
  const hover = useCallback((cardId: string, x: number, y: number) => {
    pointer.current = { x, y };
    const next = dropTarget({ x, y }, layouts.current, cardId);
    const current = targetRef.current;
    if (next?.columnId !== current?.columnId || next?.index !== current?.index) {
      targetRef.current = next;
      setTarget(next);
    }
  }, []);
  const end = useCallback(
    async (cardId: string, canceled: boolean, x: number, y: number) => {
      // A quick drag can end before the rectangles measured at lift are known.
      await measuring.current;
      // The end event can repeat an older position than the last move the card followed.
      const at = pointer.current ?? { x, y };
      pointer.current = null;
      // Auto-scroll may have moved everything since the last measurement.
      await refreshLayouts();
      const final = dropTarget(at, layouts.current, cardId);
      if (!canceled && final !== null) {
        place(cardId, final);
      }
      targetRef.current = null;
      setTarget(null);
      setDrag(null);
      dragging.current = false;
      lastDropAt.current = Date.now();
    },
    [place, refreshLayouts],
  );

  const columnName = (column: BoardColumn) => (column.is_inbox ? t("board.inbox") : column.name);
  const menuCard =
    board.columns.flatMap((c) => c.cards).find((c) => c.task_id === menuCardId) ?? null;
  const columnIds = board.columns.map((c) => c.id);
  const draggedId = drag?.card.task_id ?? "";
  dragIdRef.current = draggedId;

  const followPointer = useCallback(
    (x: number, y: number) => {
      if (!dragging.current) {
        return;
      }
      pointer.current = { x, y };
      const id = dragIdRef.current;
      if (id !== "") {
        hover(id, x, y);
      }
    },
    [hover],
  );
  useWebPointer(draggedId !== "", followPointer);

  // Near an edge, the board scrolls sideways and the column under the card scrolls up or down.
  useEffect(() => {
    if (draggedId === "") {
      return;
    }
    let ticks = 0;
    let boardRect: Rect | null = null;
    void measure(boardViewportRef.current).then((rect) => {
      boardRect = rect;
    });
    const timer = setInterval(() => {
      const at = pointer.current;
      if (at === null || boardRect === null) {
        return;
      }
      let moved = false;
      const dx = autoScrollStep(at.x, boardRect.x, boardRect.width);
      if (dx !== 0) {
        const limit = Math.max(0, boardContentWidth.current - boardWidth.current);
        const next = Math.max(0, Math.min(limit, boardScrollX.current + dx));
        if (next !== boardScrollX.current) {
          boardScrollX.current = next;
          boardScrollRef.current?.scrollTo({ x: next, animated: false });
          moved = true;
        }
      }
      const columnId = targetRef.current?.columnId;
      const handle = columnId === undefined ? undefined : columnHandles.current.get(columnId);
      const column = layouts.current.find((c) => c.id === columnId);
      if (handle !== undefined && column !== undefined) {
        const dy = autoScrollStep(at.y, column.rect.y, column.rect.height);
        if (dy !== 0 && handle.scrollBy(dy)) {
          moved = true;
        }
      }
      ticks += 1;
      if (moved && ticks % REMEASURE_TICKS === 0) {
        void refreshLayouts().then(() => {
          const latest = pointer.current;
          if (latest !== null) {
            hover(draggedId, latest.x, latest.y);
          }
        });
      }
    }, AUTO_SCROLL_TICK_MS);
    return () => {
      clearInterval(timer);
    };
  }, [draggedId, hover, refreshLayouts]);

  return (
    <View ref={rootRef} collapsable={false} className="gap-3">
      <View ref={boardViewportRef} collapsable={false}>
        <ScrollView
          ref={boardScrollRef}
          horizontal
          contentContainerClassName="gap-3 pb-2"
          scrollEventThrottle={16}
          onLayout={(event) => {
            boardWidth.current = event.nativeEvent.layout.width;
          }}
          onContentSizeChange={(width) => {
            boardContentWidth.current = width;
          }}
          onScroll={(event) => {
            boardScrollX.current = event.nativeEvent.contentOffset.x;
          }}
        >
          {board.columns.map((column, columnIndex) => {
            const cardIds = column.cards.map((card) => card.task_id);
            const indicator =
              target?.columnId === column.id
                ? indicatorPosition(cardIds, draggedId, target.index)
                : null;
            return (
              <View
                key={column.id}
                ref={(view) => {
                  if (view === null) columnRefs.current.delete(column.id);
                  else columnRefs.current.set(column.id, view);
                }}
                collapsable={false}
                testID={`column-${column.id}`}
                className="self-start"
                style={{
                  width: COLUMN_WIDTH,
                  gap: 10,
                  padding: 12,
                  borderRadius: 16,
                  backgroundColor: c["surface-sunken"],
                }}
              >
                <ColumnHeader
                  key={`${column.id}:${column.name}`}
                  column={column}
                  title={columnName(column)}
                  left={columnStepTarget(columnIds, columnIndex, "left")}
                  right={columnStepTarget(columnIds, columnIndex, "right")}
                  busy={columnChange.isPending}
                  onUpdate={(body) => {
                    columnChange.mutate({ type: "update", id: column.id, body });
                  }}
                  onDelete={() => {
                    columnChange.mutate({ type: "delete", id: column.id });
                  }}
                />
                <ColumnCards
                  cards={column.cards}
                  draggedId={draggedId}
                  indicator={indicator}
                  emptyLabel={t("board.emptyColumn")}
                  register={(handle) => {
                    if (handle === null) columnHandles.current.delete(column.id);
                    else columnHandles.current.set(column.id, handle);
                  }}
                  renderCard={(card) => (
                    <DraggableCard
                      card={card}
                      today={today}
                      lifted={draggedId === card.task_id}
                      offset={offset}
                      registerRef={(view) => {
                        if (view === null) cardRefs.current.delete(card.task_id);
                        else cardRefs.current.set(card.task_id, view);
                      }}
                      onStart={start}
                      onMove={hover}
                      onEnd={end}
                      onOpen={() => {
                        if (!pressOpensCard(dragging.current, lastDropAt.current, Date.now())) {
                          return;
                        }
                        openItem("task", card.task_id);
                      }}
                      onMenu={() => {
                        setMenuCardId(card.task_id);
                      }}
                    />
                  )}
                />
              </View>
            );
          })}
          {addingColumn ? (
            <View
              className="self-start"
              style={{
                width: COLUMN_WIDTH,
                gap: 8,
                padding: 12,
                borderRadius: 16,
                backgroundColor: c["surface-sunken"],
              }}
            >
              <Input
                label={t("board.newColumn")}
                value={newColumn}
                maxLength={60}
                autoFocus
                onChangeText={setNewColumn}
                onSubmitEditing={() => {
                  if (newColumn.trim() !== "") {
                    columnChange.mutate({ type: "create", name: newColumn.trim() });
                  }
                }}
              />
              <View className="flex-row" style={{ gap: 8 }}>
                <Button
                  title={t("board.addColumn")}
                  size="dense"
                  disabled={columnChange.isPending || newColumn.trim() === ""}
                  onPress={() => {
                    columnChange.mutate({ type: "create", name: newColumn.trim() });
                  }}
                />
                <Button
                  title={t("board.cancel")}
                  variant="quiet"
                  size="dense"
                  onPress={() => {
                    setAddingColumn(false);
                    setNewColumn("");
                  }}
                />
              </View>
            </View>
          ) : (
            <StatePressable
              accessibilityRole="button"
              accessibilityLabel={t("board.addColumn")}
              onPress={() => {
                setAddingColumn(true);
              }}
              className="flex-row items-center justify-center self-start"
              style={({ hovered, pressed }) => ({
                width: COLUMN_WIDTH,
                height: 64,
                gap: 8,
                borderRadius: 16,
                borderWidth: 1.5,
                borderStyle: "dashed",
                borderColor: hovered ? c["ink-subtle"] : c["border-strong"],
                backgroundColor: pressed ? c["surface-2"] : "transparent",
                ...webTransition(),
              })}
            >
              <Icon icon="add" size={18} color={c["ink-muted"]} />
              <Text weight={600} tone="muted" style={{ fontSize: 15 }}>
                {t("board.addColumn")}
              </Text>
            </StatePressable>
          )}
        </ScrollView>
      </View>
      {failed ? (
        <Text tone="danger" accessibilityRole="alert">
          {t("board.failed")}
        </Text>
      ) : null}
      {drag !== null ? (
        <DragOverlay origin={drag.origin} offset={offset}>
          <CardBody card={drag.card} today={today} />
        </DragOverlay>
      ) : null}
      <MoveCardSheet
        board={board}
        card={menuCard}
        columnName={columnName}
        onMove={place}
        onClose={() => {
          setMenuCardId(null);
        }}
      />
    </View>
  );
}

/** The personal kanban (PRD G6, ADR-0018), narrowed by the tag strip and a quick filter. */
export function KanbanBoard({ quick = "all", today }: { quick?: QuickFilter; today: string }) {
  const { t } = useTranslation();
  const api = useApi();
  const board = useQuery({ queryKey: BOARD_KEY, queryFn: api.board.get });
  const { ids } = useTagFilter();
  if (board.isPending) {
    return <Text tone="muted">{t("common.loading")}</Text>;
  }
  if (board.isError) {
    return (
      <EmptyState
        title={t("board.loadFailed")}
        action={{
          title: t("items.detail.retry"),
          onPress: () => {
            void board.refetch();
          },
        }}
      />
    );
  }
  // Moves name the visible card to land after, so a filtered board still moves correctly.
  return (
    <BoardColumns
      board={quickFilterBoard(filterBoard(board.data, ids), quick, today)}
      today={today}
    />
  );
}
