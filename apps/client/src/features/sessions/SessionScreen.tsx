import { ApiError } from "@secondbrain/api-client";
import { useApi, useIdempotentMutation } from "@secondbrain/api-client/react";
import type {
  CountdownEnd,
  PomodoroConfig,
  TimerCommand,
  WorkSession,
} from "@secondbrain/api-types";
import {
  Button,
  Card,
  EmptyState,
  Icon,
  IconButton,
  Input,
  Sheet,
  StatePressable,
  Text,
  themes,
  useBreakpoint,
  useScheme,
  webTransition,
} from "@secondbrain/ui";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useRouter } from "expo-router";
import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Pressable, View } from "react-native";

import { useServerEvent } from "@/connectivity";
import { useSession } from "@/features/auth";
import { Screen } from "@/features/shell";
import { useDevicePref } from "@/lib/device-prefs";
import { kindLabel } from "@/lib/items";

import { endAlert } from "./endAlert";
import { ClockRing, FocusMode } from "./FocusMode";
import type { AlertPermission } from "./endAlertTypes";
import { useItemTitles } from "./itemTitles";
import { SessionWidgets } from "./SessionWidgets";
import { useEndAlert } from "./useEndAlert";
import { listHref, Participants, SessionList, SHARED_KEY } from "./SharedSessions";
import {
  clockFace,
  clockTime,
  clockOffset,
  formatClock,
  loggedItems,
  parseMinutes,
  type Preset,
  PRESETS,
  presetStart,
  segmentLog,
} from "./model";

/** The open session and the server clock's offset from ours when it was read. */
interface Loaded {
  session: WorkSession;
  offset: number;
}

/** The clock's size; the text variants stop at headings. */
const CLOCK_STYLE = { fontSize: 56, lineHeight: 64 } as const;

const SESSION_KEY = ["session", "current"] as const;

const loaded = (session: WorkSession): Loaded | null =>
  session.open ? { session, offset: clockOffset(session.server_time, Date.now()) } : null;

/** Items time can go to (W3). */
const SESSION_KINDS = ["task", "routine", "tracker", "page"];

/** The local clock, ticking every second while `ticking`. */
function useNow(ticking: boolean, changed: unknown): number {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    setNow(Date.now());
    if (!ticking) return undefined;
    const id = setInterval(() => {
      setNow(Date.now());
    }, 1000);
    return () => {
      clearInterval(id);
    };
  }, [ticking, changed]);
  return now;
}

/**
 * Work session (PRD W1-W4, W6, W10, ARCHITECTURE §11): the server owns the timer. The entry
 * screen lists the caller's open sessions (W10); `personal` opens the personal one (or the form
 * that starts it), `sharedId` a session shared with friends: the same timer for everyone, one's
 * own item and log.
 */
export function SessionScreen({
  sharedId,
  personal = false,
  itemId,
}: {
  sharedId?: string | undefined;
  personal?: boolean;
  /** The item chosen at first in the form, e.g. from a task's panel (W3). */
  itemId?: string | undefined;
}) {
  const { t } = useTranslation();
  const api = useApi();
  const client = useQueryClient();
  const shared = sharedId !== undefined && sharedId !== "";
  const list = !shared && !personal;
  const key = shared ? (["session", sharedId] as const) : SESSION_KEY;
  const session = useQuery({
    queryKey: key,
    queryFn: async () => {
      try {
        return loaded(await (shared ? api.sessions.get(sharedId) : api.sessions.current()));
      } catch (error) {
        if (error instanceof ApiError && error.status === 404) return null;
        throw error;
      }
    },
    enabled: !list,
  });
  // Another device, tab or participant changed the timer: read it again.
  useServerEvent("session.timer", () => {
    void client.invalidateQueries({ queryKey: ["session"] });
    void client.invalidateQueries({ queryKey: SHARED_KEY });
  });

  const router = useRouter();
  const compact = useBreakpoint() === "compact";
  const [collapsed, setCollapsed] = useDevicePref("session.widgets.collapsed", false);
  const settle = (next: WorkSession) => {
    client.setQueryData(key, loaded(next));
  };
  const backToList = () => {
    void client.invalidateQueries({ queryKey: ["sessions"] });
    router.replace(listHref);
  };
  // "25 dakikalık oturumu başlat": the session opens and its first slice starts at once (W1-W3).
  const open = useIdempotentMutation<WorkSession, OpenChoice>(
    async ({ pomodoro, start }, idempotencyKey) => {
      const opened = await api.sessions.open({ pomodoro }, { idempotencyKey });
      return api.sessions.command(
        opened.id,
        { command: "start", ...start },
        { idempotencyKey: `${idempotencyKey}-start` },
      );
    },
    { onSuccess: settle },
  );

  const main = list ? (
    <SessionList />
  ) : (
    <>
      {shared && session.data === null ? null : (
        <View className="self-start">
          <Button
            title={t("sessions.shared.back")}
            variant="ghost"
            size="sm"
            onPress={backToList}
          />
        </View>
      )}
      {session.isPending ? (
        <Text tone="muted">{t("common.loading")}</Text>
      ) : session.isError ? (
        <EmptyState
          title={t("sessions.loadFailed")}
          action={{
            title: t("items.detail.retry"),
            onPress: () => {
              void session.refetch();
            },
          }}
        />
      ) : session.data === null ? (
        shared ? (
          <EmptyState
            title={t("sessions.shared.gone")}
            action={{ title: t("sessions.shared.back"), onPress: backToList }}
          />
        ) : (
          <OpenForm
            itemId={itemId}
            busy={open.isPending}
            failed={open.isError}
            onOpen={(choice) => {
              open.mutate(choice);
            }}
          />
        )
      ) : (
        <Timer
          loaded={session.data}
          onChange={settle}
          onClosed={() => {
            if (!shared) client.setQueryData(SESSION_KEY, null);
            backToList();
          }}
          onConflict={() => {
            void session.refetch();
          }}
        />
      )}
    </>
  );

  // W5 next to the session (§6.7, T7.6.14): a narrow column on wide screens that folds away and
  // stays folded on this device; folded sections under the session on phones.
  const header = (
    <View style={{ paddingTop: compact ? 16 : 32 }}>
      <Text variant="page" aria-hidden accessibilityElementsHidden>
        {t("nav.session")}
      </Text>
      <Text variant="small" tone="muted">
        {t("sessions.page.subtitle")}
      </Text>
    </View>
  );

  return (
    <Screen title={t("nav.session")} width="wide" header={header}>
      {compact ? (
        <>
          {main}
          <SessionWidgets layout="sections" />
        </>
      ) : (
        <View className="flex-row items-start gap-4">
          <View className="gap-4" style={{ flex: 1, minWidth: 0 }}>
            {main}
          </View>
          {collapsed ? (
            <IconButton
              icon="stats"
              label={t("sessions.widgets.show")}
              onPress={() => {
                setCollapsed(false);
              }}
            />
          ) : (
            <View testID="session-widgets" className="gap-2" style={{ width: WIDGETS_WIDTH }}>
              <View className="flex-row items-center justify-between">
                <Text variant="small" weight={600}>
                  {t("sessions.stats.title")}
                </Text>
                <IconButton
                  icon="forward"
                  size="sm"
                  label={t("sessions.widgets.hide")}
                  onPress={() => {
                    setCollapsed(true);
                  }}
                />
              </View>
              <SessionWidgets layout="column" />
            </View>
          )}
        </View>
      )}
    </Screen>
  );
}

/** Width of the statistics column on wide screens. */
const WIDGETS_WIDTH = 300;

/** What "start" sends: the session's lengths and its first slice. */
interface OpenChoice {
  pomodoro: PomodoroConfig;
  start: { mode: "pomodoro" | "stopwatch"; planned_ms?: number; item_id?: string };
}

/** The work lengths offered first (design: Çalışma oturumu); `null` counts up with no end. */
const LENGTHS = [25, 50, 90, null] as const;
const SHORT_BREAK = 5;
const LONG_BREAK = 15;

/**
 * "Yeni oturum" (design: Çalışma oturumu; W1-W3): a work length or open-ended, an optional item,
 * then one button that opens the session and starts it. Break lengths and what happens at zero
 * stay in the session's settings (W2, W8).
 */
function OpenForm({
  itemId,
  busy,
  failed,
  onOpen,
}: {
  itemId: string | undefined;
  busy: boolean;
  failed: boolean;
  onOpen: (choice: OpenChoice) => void;
}) {
  const { t } = useTranslation();
  const c = themes[useScheme()];
  const [length, setLength] = useState<number | null>(25);
  const api = useApi();
  const preset = useQuery({
    queryKey: ["item", itemId],
    queryFn: () => api.items.get(itemId ?? ""),
    enabled: itemId !== undefined,
  });
  // `undefined` until something is picked here: the item the form was opened for stands.
  const [picked, setItem] = useState<{ id: string; title: string } | null | undefined>();
  const item =
    picked !== undefined
      ? picked
      : preset.data === undefined
        ? null
        : { id: preset.data.id, title: preset.data.title };
  const [picking, setPicking] = useState(false);
  const submit = () => {
    const work = length ?? 25;
    onOpen({
      pomodoro: {
        work_ms: work * 60_000,
        short_break_ms: SHORT_BREAK * 60_000,
        long_break_ms: LONG_BREAK * 60_000,
      },
      start: {
        ...(length === null
          ? { mode: "stopwatch" as const }
          : { mode: "pomodoro" as const, planned_ms: work * 60_000 }),
        ...(item === null ? {} : { item_id: item.id }),
      },
    });
  };
  return (
    <View
      style={{
        gap: 20,
        padding: 24,
        backgroundColor: c.surface,
        borderWidth: 1,
        borderColor: c.border,
        borderRadius: 20,
      }}
    >
      <Text variant="section" style={{ fontSize: 24, lineHeight: 30 }}>
        {t("sessions.startTitle")}
      </Text>
      <View style={{ gap: 10 }}>
        <Text weight={600}>{t("sessions.form.length")}</Text>
        <View role="radiogroup" className="flex-row" style={{ gap: 10 }}>
          {LENGTHS.map((minutes) => {
            const selected = length === minutes;
            const label =
              minutes === null
                ? t("sessions.form.open")
                : t("sessions.form.minutes", { count: minutes });
            return (
              <StatePressable
                key={String(minutes)}
                accessibilityRole="radio"
                accessibilityState={{ checked: selected }}
                aria-checked={selected}
                accessibilityLabel={label}
                onPress={() => {
                  setLength(minutes);
                }}
                className="flex-1 items-center justify-center"
                style={({ hovered }) => ({
                  height: 72,
                  gap: 2,
                  borderRadius: 14,
                  borderWidth: selected ? 2 : 1,
                  borderColor: selected ? c.primary : hovered ? c["border-strong"] : c.border,
                  backgroundColor: selected ? c["primary-soft"] : c.surface,
                  ...webTransition(),
                })}
              >
                <Text
                  aria-hidden
                  variant="section"
                  weight={700}
                  numeric
                  tone="inherit"
                  style={{
                    fontSize: 22,
                    lineHeight: 28,
                    color: selected ? c["primary-ink"] : c.ink,
                  }}
                >
                  {minutes === null ? "∞" : String(minutes)}
                </Text>
                <Text aria-hidden variant="meta" weight={selected ? 600 : 400} tone="muted">
                  {minutes === null ? t("sessions.form.free") : t("sessions.form.unit")}
                </Text>
              </StatePressable>
            );
          })}
        </View>
        <Text variant="meta" tone="muted">
          {length === null
            ? t("sessions.form.openHint")
            : t("sessions.form.breakHint", { minutes: SHORT_BREAK })}
        </Text>
      </View>
      <View style={{ gap: 8 }}>
        <Text weight={600}>
          {t("sessions.form.item")}{" "}
          <Text weight={400} tone="muted">
            {t("sessions.form.optional")}
          </Text>
        </Text>
        <View className="flex-row flex-wrap items-center" style={{ gap: 8 }}>
          {item === null ? null : <Text weight={600}>{item.title}</Text>}
          <Button
            title={item === null ? t("sessions.pickItem") : t("sessions.changeItem")}
            variant="secondary"
            size="dense"
            onPress={() => {
              setPicking(true);
            }}
          />
        </View>
      </View>
      {failed ? <Text tone="danger">{t("sessions.saveFailed")}</Text> : null}
      <Button
        title={
          length === null
            ? t("sessions.form.startOpen")
            : t("sessions.form.start", { count: length })
        }
        leading={<Icon icon="start" size={18} color={c["on-primary"]} />}
        loading={busy}
        // The item it was opened for is still loading: starting now would lose it.
        disabled={busy || (picked === undefined && preset.isLoading)}
        onPress={submit}
      />
      <ItemPicker
        visible={picking}
        current={item?.id ?? null}
        onClose={() => {
          setPicking(false);
        }}
        onPick={(id, title) => {
          setPicking(false);
          setItem(id === null ? null : { id, title: title ?? "" });
        }}
      />
    </View>
  );
}

function Timer({
  loaded: { session, offset },
  onChange,
  onClosed,
  onConflict,
}: {
  loaded: Loaded;
  onChange: (session: WorkSession) => void;
  onClosed: () => void;
  onConflict: () => void;
}) {
  const { t } = useTranslation();
  const api = useApi();
  const [preset, setPreset] = useState<Preset>("pomodoro");
  const [picking, setPicking] = useState(false);
  const { timer } = session;
  const running = timer.state === "running";
  const now = useNow(running, session) + offset;
  const face = clockFace(timer, now);
  // Stopped: the chosen preset's length, so the clock shows what a start would count.
  const planned = presetStart(preset, session.pomodoro).planned_ms;
  const onEnd: CountdownEnd = session.pomodoro.on_end ?? "stop";
  const runningOver = timer.state !== "stopped" && face.overtime;
  // W8: past zero a countdown either keeps counting (shown as "+mm:ss") or the server stops it.
  const shown =
    timer.state === "stopped"
      ? formatClock(planned ?? 0, true)
      : runningOver && onEnd === "continue"
        ? `+${formatClock(face.overMs)}`
        : formatClock(face.ms, face.countdown);
  // The server stops it at zero when it is next read: read it once the clock gets there.
  const expired = running && face.overtime && onEnd === "stop";
  const askedFor = useRef<string | null>(null);
  useEffect(() => {
    if (!expired || askedFor.current === timer.started_at) return;
    askedFor.current = timer.started_at;
    onConflict();
  }, [expired, onConflict, timer.started_at]);
  const [ring, setRing] = useDevicePref("session.ring", false);
  // A countdown counting down; resuming after a pause schedules the alert again.
  const counting = running && face.countdown && !face.overtime;
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [focus, setFocus] = useState(false);
  // A slice that ended (here, at zero or on another device) leaves focus mode for good: the next
  // start opens on the session screen.
  useEffect(() => {
    if (timer.state === "stopped") setFocus(false);
  }, [timer.state]);
  // A fresh form, with the session's current settings, each time the sheet opens.
  const [settingsRound, setSettingsRound] = useState(0);
  const log = segmentLog(session.segments, timer, now);
  const titleIds = loggedItems(session.segments);
  if (timer.item_id !== null && !titleIds.includes(timer.item_id)) titleIds.push(timer.item_id);
  const items = useItemTitles(titleIds);
  const itemTitle = (id: string | null) =>
    id === null ? null : (items.get(id)?.title ?? t("sessions.hiddenItem"));

  const command = useIdempotentMutation<WorkSession, TimerCommand>(
    (body, idempotencyKey) => api.sessions.command(session.id, body, { idempotencyKey }),
    {
      onSuccess: onChange,
      onError: (error) => {
        if (error instanceof ApiError && error.status === 409) onConflict();
      },
    },
  );
  const { state } = useSession();
  const me = state.status === "signedIn" ? state.user.id : null;
  // W6: the one who opened it ends it for everyone; the others leave.
  const leaves = session.shared && session.created_by !== me;
  const close = useIdempotentMutation<unknown, undefined>(
    (_, idempotencyKey) =>
      leaves
        ? api.sessions.leave(session.id, { idempotencyKey })
        : api.sessions.close(session.id, { idempotencyKey }),
    { onSuccess: onClosed },
  );
  const busy = command.isPending || close.isPending;
  const send = (body: TimerCommand) => {
    // A tap unlocks sound, so the ring can play when the countdown ends in the background.
    if (ring && (body.command === "start" || body.command === "resume")) endAlert.prime();
    command.mutate(body);
  };
  const item = itemTitle(timer.item_id);
  useEndAlert({
    runKey: counting ? timer.started_at : null,
    leftMs: face.ms,
    ring,
    notice: {
      title: t(timer.mode === "pomodoro" ? "sessions.endNotice.work" : "sessions.endNotice.rest"),
      body: item ?? t("sessions.timeUp"),
    },
  });
  const c = themes[useScheme()];
  // How much of a countdown has gone; a stopwatch or a stopped clock has no end to measure.
  const share =
    timer.state === "stopped" || timer.planned_ms === null || timer.planned_ms <= 0
      ? null
      : 1 - face.ms / timer.planned_ms;
  const modeLabel =
    timer.state === "stopped" || timer.mode === null
      ? t("sessions.stopped")
      : t(`sessions.modes.${timer.mode}`);

  return (
    <View className="gap-4">
      <View
        className="items-center"
        style={{
          gap: 14,
          padding: 24,
          backgroundColor: c.surface,
          borderWidth: 1,
          borderColor: c.border,
          borderRadius: 20,
        }}
      >
        <View className="w-full flex-row items-center" style={{ gap: 8 }}>
          <Text variant="eyebrow" tone="muted" style={{ flex: 1 }}>
            {modeLabel}
            {timer.state === "paused" ? ` · ${t("sessions.paused")}` : ""}
          </Text>
          {timer.state === "stopped" ? null : (
            <Button
              title={t("sessions.focus.open")}
              variant="quiet"
              size="sm"
              leading={<Icon icon="maximize" size={16} color={c.ink} />}
              onPress={() => {
                setFocus(true);
              }}
            />
          )}
          <IconButton
            icon="settings"
            size="sm"
            label={t("sessions.settings.open")}
            onPress={() => {
              setSettingsRound((round) => round + 1);
              setSettingsOpen(true);
            }}
          />
        </View>
        <ClockRing size={240} share={share}>
          <Text
            accessibilityRole="timer"
            accessibilityLabel={t("sessions.clock")}
            weight={600}
            numeric
            style={CLOCK_STYLE}
          >
            {shown}
          </Text>
        </ClockRing>
        {runningOver ? (
          <Text tone="muted">
            {onEnd === "continue"
              ? t("sessions.overtime", { minutes: Math.floor(face.overMs / 60_000) })
              : t("sessions.timeUp")}
          </Text>
        ) : null}
        <View className="flex-row flex-wrap items-center justify-center gap-2">
          <Text tone={item === null ? "muted" : "default"}>{item ?? t("sessions.noItem")}</Text>
          <Button
            title={item === null ? t("sessions.pickItem") : t("sessions.changeItem")}
            variant="ghost"
            size="sm"
            disabled={busy || running}
            onPress={() => {
              setPicking(true);
            }}
          />
        </View>
        {running ? (
          <Text variant="meta" tone="muted">
            {t("sessions.pauseToSwitch")}
          </Text>
        ) : null}

        {timer.state === "stopped" ? (
          <View className="w-full gap-3">
            <View className="flex-row flex-wrap justify-center gap-2">
              {PRESETS.map((p) => (
                <Pressable
                  key={p}
                  accessibilityRole="radio"
                  accessibilityState={{ selected: preset === p }}
                  accessibilityLabel={t(`sessions.presets.${p}`)}
                  onPress={() => {
                    setPreset(p);
                  }}
                  className={`rounded-full border px-3 py-1.5 ${
                    preset === p ? "border-primary bg-primary/10" : "border-border"
                  }`}
                >
                  <PresetLabel preset={p} pomodoro={session.pomodoro} />
                </Pressable>
              ))}
            </View>
            <View className="self-center">
              <Button
                title={t("sessions.start")}
                disabled={busy}
                onPress={() => {
                  const start = presetStart(preset, session.pomodoro);
                  send({
                    command: "start",
                    ...start,
                    ...(timer.item_id === null ? {} : { item_id: timer.item_id }),
                  });
                }}
              />
            </View>
          </View>
        ) : (
          <View className="flex-row gap-2">
            {running ? (
              <Button
                title={t("sessions.pause")}
                disabled={busy}
                onPress={() => {
                  send({ command: "pause" });
                }}
              />
            ) : (
              <Button
                title={t("sessions.resume")}
                disabled={busy}
                onPress={() => {
                  send({ command: "resume" });
                }}
              />
            )}
            <Button
              title={t("sessions.stop")}
              variant="secondary"
              disabled={busy}
              onPress={() => {
                send({ command: "stop" });
              }}
            />
          </View>
        )}
        {command.isError ? <Text tone="danger">{t("sessions.saveFailed")}</Text> : null}
      </View>

      <FocusMode
        visible={focus && timer.state !== "stopped"}
        clock={shown}
        share={share}
        caption={
          timer.state === "paused"
            ? t("sessions.paused")
            : face.countdown && !runningOver
              ? t("sessions.focus.left", { mode: modeLabel })
              : modeLabel
        }
        item={item}
        running={running}
        canResume={timer.state === "paused"}
        busy={busy}
        onPause={() => {
          send({ command: "pause" });
        }}
        onResume={() => {
          send({ command: "resume" });
        }}
        onStop={() => {
          send({ command: "stop" });
        }}
        onMinimise={() => {
          setFocus(false);
        }}
      />

      <SettingsSheet
        key={settingsRound}
        visible={settingsOpen}
        session={session}
        ring={ring}
        onRing={setRing}
        onClose={() => {
          setSettingsOpen(false);
        }}
        onSaved={(next) => {
          setSettingsOpen(false);
          onChange(next);
        }}
      />

      {session.shared ? <Participants session={session} me={me} /> : null}

      <Card className="gap-2">
        <Text variant="section">{t("sessions.log")}</Text>
        {log.length === 0 ? (
          <Text tone="muted">{t("sessions.emptyLog")}</Text>
        ) : (
          log.map((entry) => {
            const title = itemTitle(entry.itemId);
            const what =
              entry.mode === "break"
                ? t("sessions.logBreak", { minutes: entry.minutes })
                : title === null
                  ? t("sessions.logWork", { minutes: entry.minutes })
                  : t("sessions.logItem", { minutes: entry.minutes, title });
            // W4: the times it started, paused, resumed and stopped, and how long it stood.
            const times = entry.events
              .map((event) => t(`sessions.events.${event.kind}`, { time: clockTime(event.at) }))
              .join(" · ");
            const paused =
              entry.pausedMinutes > 0
                ? ` · ${t("sessions.logPaused", { minutes: entry.pausedMinutes })}`
                : "";
            return (
              <View key={entry.id} className="gap-0.5">
                <Text tone={entry.current ? "default" : "muted"}>
                  {entry.current ? `${what} · ${t("sessions.now")}` : what}
                  {paused}
                </Text>
                <Text variant="meta" tone="muted">
                  {times}
                </Text>
              </View>
            );
          })
        )}
      </Card>

      <View className="self-start">
        <Button
          title={
            session.shared
              ? leaves
                ? t("sessions.shared.leave")
                : t("sessions.shared.closeForAll")
              : t("sessions.close")
          }
          variant="ghost"
          disabled={busy}
          onPress={() => {
            close.mutate(undefined);
          }}
        />
      </View>
      {close.isError ? <Text tone="danger">{t("sessions.saveFailed")}</Text> : null}

      <ItemPicker
        visible={picking}
        onClose={() => {
          setPicking(false);
        }}
        current={timer.item_id}
        onPick={(itemId) => {
          setPicking(false);
          send(
            itemId === null
              ? { command: "switch_item" }
              : { command: "switch_item", item_id: itemId },
          );
        }}
      />
    </View>
  );
}

function PresetLabel({ preset, pomodoro }: { preset: Preset; pomodoro: PomodoroConfig }) {
  const { t } = useTranslation();
  const { planned_ms } = presetStart(preset, pomodoro);
  const name = t(`sessions.presets.${preset}`);
  return (
    <Text>
      {planned_ms === undefined
        ? name
        : t("sessions.presetWithMinutes", { name, minutes: Math.round(planned_ms / 60_000) })}
    </Text>
  );
}

/** Picks the item the time goes to, or none (W3). Rows are pressed; no hover. */
function ItemPicker({
  visible,
  current,
  onClose,
  onPick,
}: {
  visible: boolean;
  current: string | null;
  onClose: () => void;
  onPick: (itemId: string | null, title?: string) => void;
}) {
  const { t } = useTranslation();
  const api = useApi();
  const [query, setQuery] = useState("");
  const items = useQuery({
    queryKey: ["session-candidates"],
    enabled: visible,
    queryFn: () => api.items.filter({ kinds: SESSION_KINDS }, { limit: 200 }),
  });
  const needle = query.trim().toLocaleLowerCase();
  const candidates = items.isSuccess
    ? items.data.items.filter(
        (item) =>
          item.deleted_at === null &&
          item.id !== current &&
          (needle === "" || item.title.toLocaleLowerCase().includes(needle)),
      )
    : [];
  return (
    <Sheet
      visible={visible}
      onClose={onClose}
      title={t("sessions.pickerTitle")}
      closeLabel={t("tags.close")}
    >
      <View className="gap-3">
        <Input label={t("sessions.search")} value={query} onChangeText={setQuery} />
        {current !== null ? (
          <IconButton
            icon="clear"
            label={t("sessions.clearItem")}
            onPress={() => {
              onPick(null);
            }}
          />
        ) : null}
        {items.isPending ? (
          <Text tone="muted">{t("common.loading")}</Text>
        ) : items.isError ? (
          <IconButton
            icon="retry"
            label={t("items.detail.retry")}
            onPress={() => {
              void items.refetch();
            }}
          />
        ) : candidates.length === 0 ? (
          <Text tone="muted">{t("sessions.noCandidates")}</Text>
        ) : (
          candidates.map((item) => {
            const kind = t(`items.kinds.${kindLabel(item.kind)}`);
            return (
              <Pressable
                key={item.id}
                accessibilityRole="button"
                accessibilityLabel={`${kind}: ${item.title}`}
                onPress={() => {
                  onPick(item.id, item.title);
                }}
                className="gap-0.5 rounded-md border border-border p-3"
              >
                <Text variant="meta" tone="muted">
                  {kind}
                </Text>
                <Text>{item.title}</Text>
              </Pressable>
            );
          })
        )}
      </View>
    </Sheet>
  );
}

/** The session's settings, changed mid-session (W2, W8): lengths from the next start, and
 * what a countdown does at zero. */
function SettingsSheet({
  visible,
  session,
  ring,
  onRing,
  onClose,
  onSaved,
}: {
  visible: boolean;
  session: WorkSession;
  ring: boolean;
  onRing: (ring: boolean) => void;
  onClose: () => void;
  onSaved: (session: WorkSession) => void;
}) {
  const { t } = useTranslation();
  const api = useApi();
  const { pomodoro } = session;
  const asMinutes = (ms: number) => String(Math.round(ms / 60_000));
  const [work, setWork] = useState(() => asMinutes(pomodoro.work_ms));
  const [short, setShort] = useState(() => asMinutes(pomodoro.short_break_ms));
  const [long, setLong] = useState(() => asMinutes(pomodoro.long_break_ms));
  const [onEnd, setOnEnd] = useState<CountdownEnd>(pomodoro.on_end ?? "stop");
  const [invalid, setInvalid] = useState(false);
  const save = useIdempotentMutation<WorkSession, PomodoroConfig>(
    (body, idempotencyKey) =>
      api.sessions.update(session.id, { pomodoro: body }, { idempotencyKey }),
    { onSuccess: onSaved },
  );
  const fields = [
    { label: t("sessions.lengths.work"), value: work, set: setWork },
    { label: t("sessions.lengths.shortBreak"), value: short, set: setShort },
    { label: t("sessions.lengths.longBreak"), value: long, set: setLong },
  ];
  return (
    <Sheet
      visible={visible}
      onClose={onClose}
      title={t("sessions.settings.title")}
      closeLabel={t("tags.close")}
      footer={
        <View className="flex-row justify-end">
          <Button
            title={t("sessions.settings.save")}
            loading={save.isPending}
            onPress={() => {
              const minutes = [work, short, long].map(parseMinutes);
              if (minutes.some((m) => m === null)) {
                setInvalid(true);
                return;
              }
              setInvalid(false);
              const [w = 25, s = 5, l = 15] = minutes.map((m) => m ?? 0);
              save.mutate({
                work_ms: w * 60_000,
                short_break_ms: s * 60_000,
                long_break_ms: l * 60_000,
                on_end: onEnd,
              });
            }}
          />
        </View>
      }
    >
      <View className="gap-3">
        <Text tone="muted">{t("sessions.settings.hint")}</Text>
        <View className="flex-row flex-wrap gap-3">
          {fields.map((field) => (
            <View key={field.label} className="min-w-24 flex-1">
              <Input
                label={field.label}
                value={field.value}
                keyboardType="number-pad"
                maxLength={3}
                onChangeText={field.set}
              />
            </View>
          ))}
        </View>
        <Text variant="small" weight={600}>
          {t("sessions.settings.onEnd")}
        </Text>
        <View className="flex-row flex-wrap gap-2">
          {(["stop", "continue"] as const).map((choice) => (
            <Pressable
              key={choice}
              accessibilityRole="radio"
              accessibilityState={{ selected: onEnd === choice }}
              accessibilityLabel={t(`sessions.settings.${choice}`)}
              onPress={() => {
                setOnEnd(choice);
              }}
              className={`rounded-full border px-3 py-1.5 ${
                onEnd === choice ? "border-primary bg-primary/10" : "border-border"
              }`}
            >
              <Text>{t(`sessions.settings.${choice}`)}</Text>
            </Pressable>
          ))}
        </View>
        {invalid ? <Text tone="danger">{t("sessions.errors.minutes")}</Text> : null}
        {save.isError ? <Text tone="danger">{t("sessions.saveFailed")}</Text> : null}
        {endAlert.supported ? <DeviceAlerts ring={ring} onRing={onRing} /> : null}
      </View>
    </Sheet>
  );
}

/** W9, kept on this device rather than with the session: the ring and the notification
 * permission. Both apply right away, without Save. */
function DeviceAlerts({ ring, onRing }: { ring: boolean; onRing: (ring: boolean) => void }) {
  const { t } = useTranslation();
  const [permission, setPermission] = useState<AlertPermission | null>(null);
  useEffect(() => {
    let alive = true;
    void endAlert.permission().then((value) => {
      if (alive) setPermission(value);
    });
    return () => {
      alive = false;
    };
  }, []);
  return (
    <View className="gap-2 border-t border-border pt-3">
      <Text variant="small" weight={600}>
        {t("sessions.settings.device")}
      </Text>
      <Pressable
        accessibilityRole="switch"
        accessibilityState={{ checked: ring }}
        accessibilityLabel={t("sessions.settings.ring")}
        onPress={() => {
          if (!ring) {
            endAlert.prime();
            endAlert.ring();
          }
          onRing(!ring);
        }}
        className={`self-start rounded-full border px-3 py-1.5 ${
          ring ? "border-primary bg-primary/10" : "border-border"
        }`}
      >
        <Text>{t("sessions.settings.ring")}</Text>
      </Pressable>
      {permission === "granted" ? (
        <Text tone="muted">{t("sessions.settings.notifyOn")}</Text>
      ) : permission === "denied" ? (
        <Text tone="muted">{t("sessions.settings.notifyDenied")}</Text>
      ) : permission === "default" ? (
        <View className="self-start">
          <Button
            title={t("sessions.settings.notifyAsk")}
            variant="secondary"
            size="sm"
            onPress={() => {
              void endAlert.requestPermission().then(setPermission);
            }}
          />
        </View>
      ) : null}
    </View>
  );
}
